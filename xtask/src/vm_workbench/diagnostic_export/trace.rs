//! 两种输入环境使用同一份命令、服务和事件判据。额外检查来宾的电源请求。
use super::{ExportFacts, Result, bad, json_lines, power};
use serde_json::Value;

// 首次根探测、工作台加载、两次成功写入后的刷新分别占用 1、2、4、8。
// 取消和前置拒绝不能额外提交，终端的同名请求只能失败一次。
pub(super) const WRITE_IDS: [usize; 5] = [3, 5, 6, 7, 9];
const NEW: &str = "/data/new report.json";
const KEEP: &str = "/data/keep.json";
const REPLACE: &str = "/data/replace.json";
const SCHEMA: &str = "radishroot.command.v1";

pub(super) fn guest(output: &str, boot: [u8; 16]) -> Result<ExportFacts> {
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let replies = json_lines(output, "RR:T10:REPLY ")?;
    let (shutdown, commands) = replies
        .split_last()
        .ok_or_else(|| bad("A2 missing shutdown"))?;
    let facts = check(commands, &boot)?;
    if shutdown["schema"] != SCHEMA
        || shutdown["command_id"] != 10
        || shutdown["operation_id"] != format!("{boot}:10")
        || shutdown["output"]["action"] != "Shutdown"
    {
        return Err(bad("A2 unexpected shutdown identity"));
    }
    power::validate_request(output, shutdown, "Shutdown")?;
    Ok(facts)
}

pub(super) fn check(replies: &[Value], boot: &str) -> Result<ExportFacts> {
    if replies.len() != 9
        || boot.len() != 32
        || !boot.bytes().all(|b| b.is_ascii_hexdigit())
        || boot.bytes().all(|b| b == b'0')
    {
        return Err(bad("A2 reply count or boot identity"));
    }
    for (i, r) in replies.iter().enumerate() {
        if r["schema"] != SCHEMA
            || r["command_id"] != i + 1
            || r["ok"] != matches!(i, 0 | 3 | 5..=8)
            || match WRITE_IDS.get(i) {
                Some(seq) => r["operation_id"] != format!("{boot}:{seq}"),
                None => !r.get("operation_id").is_some_and(Value::is_null),
            }
        {
            return Err(bad(format!("A2 command identity or result #{}", i + 1)));
        }
    }
    let history = &replies[5]["output"];
    let records = history["records"]
        .as_array()
        .ok_or_else(|| bad("A2 absent operation list"))?;
    if history["kind"] != "operations" || history["evicted"] != 0 || records.len() != 9 {
        return Err(bad("A2 unexpected or evicted operations"));
    }
    for (index, record) in records.iter().enumerate() {
        let seq = index + 1;
        if record["operation_id"] != format!("{boot}:{seq}") {
            return Err(bad(format!("A2 operation sequence #{seq}")));
        }
        if !WRITE_IDS.contains(&seq)
            && (record["request_kind"] != "List"
                || record["target"] != "/data"
                || record["status"] != "Succeeded")
        {
            return Err(bad(format!("A2 unexpected service operation #{seq}")));
        }
    }
    for (i, path) in [(1, KEEP), (2, REPLACE), (4, KEEP)] {
        let record = &records[WRITE_IDS[i] - 1];
        let error = &replies[i]["error"];
        let detail = &error["detail"];
        let effect = &detail["partial_effect"];
        if error["kind"] != "service"
            || detail["code"] != "AlreadyExists"
            || detail["stage"] != "Create"
            || detail["object"] != path
            || effect["may_have_changed"] != false
            || effect["written_bytes"] != 0
            || effect["created"] != false
            || effect["persistence_confirmed"] != false
            || record["error"] != *detail
            || record["request_kind"] != "CreateText"
            || record["target"] != path
            || record["status"] != "Failed"
            || record["stage"] != "Create"
            || record["partial_effect"] != *effect
        {
            return Err(bad(format!("A2 collision or side effects #{}", i + 1)));
        }
    }
    for (reply_index, operation) in [(6, 3), (7, 5), (8, 7)] {
        let explanation = &replies[reply_index]["output"];
        let record = &records[operation - 1];
        let events = explanation["events"]
            .as_array()
            .ok_or_else(|| bad("A2 missing explanation events"))?;
        let last = events
            .last()
            .ok_or_else(|| bad("A2 empty explanation events"))?;
        if explanation["kind"] != "explanation"
            || explanation["record"] != *record
            || explanation["events_evicted"] != 0
            || last["status"] != record["status"]
            || last["stage"] != record["stage"]
            || events
                .iter()
                .any(|e| e["seq"].as_u64().is_none_or(|n| n == 0))
            || events.windows(2).any(|pair| {
                pair[0]["seq"].as_u64().and_then(|n| n.checked_add(1)) != pair[1]["seq"].as_u64()
            })
        {
            return Err(bad(format!("A2 explain changed operation #{operation}")));
        }
    }
    let volume = replies[0]["output"]["reference"]["volume"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| bad("A2 missing volume identity"))?;
    let written = |i: usize, path: &str, replace: bool| -> Result<(String, u64)> {
        let seq = WRITE_IDS[i];
        let record = &records[seq - 1];
        let effect = &record["partial_effect"];
        let output = &replies[i]["output"];
        let reference = &output["reference"];
        if output["kind"] != if replace { "overwritten" } else { "created" }
            || reference["boot_id"] != boot
            || reference["volume"] != volume
            || reference["path"] != path
            || reference["generation"] != if replace { 2 } else { 1 }
            || record["request_kind"]
                != if replace {
                    "OverwriteText"
                } else {
                    "CreateText"
                }
            || record["target"] != path
            || record["status"] != "Succeeded"
            || record["stage"] != "Complete"
            || !record.get("error").is_some_and(Value::is_null)
            || effect["created"] != !replace
            || (effect["target_truncated"] == true) != replace
            || effect["may_have_changed"] != true
            || effect["persistence_confirmed"] != true
            || effect["target_state"] != "present"
            || effect["persistence"] != "confirmed"
        {
            return Err(bad(format!("A2 write target or durability #{seq}")));
        }
        let bytes = effect["written_bytes"]
            .as_u64()
            .filter(|n| (1..=65536).contains(n))
            .ok_or_else(|| bad("A2 invalid written byte count"))?;
        Ok((format!("{boot}:{seq}"), bytes))
    };
    Ok(ExportFacts {
        boot: boot.into(),
        volume: volume.into(),
        history: records.clone(),
        created: written(0, NEW, false)?,
        replaced: written(3, REPLACE, true)?,
    })
}

// 只篡改宿主回复的副本。要求每个反例单独被拒绝，原始证据保留不变。
pub(super) fn counterexamples(replies: &[Value], boot: &str) -> Result<usize> {
    use serde_json::json;
    let changes = [
        (0, "/operation_id", json!(format!("{boot}:7"))),
        (1, "/error/detail/partial_effect/written_bytes", json!(1)),
        (3, "/output/reference/path", json!(KEEP)),
        (4, "/error/detail/code", json!("ReadOnly")),
        (
            5,
            "/output/records/6/partial_effect/persistence_confirmed",
            json!(false),
        ),
        (7, "/output/record/target", json!(REPLACE)),
        (8, "/output/events", json!([])),
    ];
    for (i, path, value) in &changes {
        let mut modified = replies.to_vec();
        let field = modified[*i]
            .pointer_mut(path)
            .ok_or_else(|| bad(format!("A2 fixture missing {path}")))?;
        *field = value.clone();
        if check(&modified, boot).is_ok() {
            return Err(bad(format!("A2 accepted corrupted command #{i} {path}")));
        }
    }
    Ok(changes.len())
}
