//! 串口和宿主使用相同的命令判据。文件区详情不进入终端结果队列，仍占命令编号。
use super::{Result, bad};
use serde_json::{Value, json};
const FIRST: &str = "/data/failed.json";
const SECOND: &str = "/data/offline.json";

pub(super) fn read(log: &str, prefix: &str) -> Result<Vec<Value>> {
    let reply = format!("{prefix}REPLY ");
    let detail = format!("{prefix}DETAIL ");
    let mut rows = Vec::new();
    for line in log.lines() {
        let (is_detail, text) = if let Some(text) = line.strip_prefix(&reply) {
            (false, text)
        } else if let Some(text) = line.strip_prefix(&detail) {
            (true, text)
        } else {
            continue;
        };
        if is_detail != matches!(rows.len(), 1 | 4) {
            return Err(bad("FileSync unexpected detail or command order"));
        }
        rows.push(serde_json::from_str(text).map_err(|e| bad(format!("FileSync reply: {e}")))?);
    }
    Ok(rows)
}

pub(super) fn accepted(reply: &Value) -> Result<u64> {
    reply["error"]["detail"]["partial_effect"]["written_bytes"]
        .as_u64()
        .filter(|n| (1..=65536).contains(n))
        .ok_or_else(|| bad("FileSync expected partial write in diagnostic size limit"))
}

fn check_events(detail: &Value, expected: &[(&str, &str)]) -> Result<()> {
    let events = detail["events"]
        .as_array()
        .ok_or_else(|| bad("FileSync detail events"))?;
    if events.len() != expected.len()
        || detail["events_evicted"] != 0
        || detail["kind"] != "explanation"
    {
        return Err(bad("FileSync incomplete explanation"));
    }
    let seq = events[0]["seq"]
        .as_u64()
        .filter(|s| *s > 0)
        .ok_or_else(|| bad("FileSync event sequence"))?;
    for (n, (event, &(stage, status))) in events.iter().zip(expected).enumerate() {
        if event["stage"] != stage
            || event["status"] != status
            || event["seq"]
                .as_u64()
                .is_none_or(|s| Some(s) != seq.checked_add(n as u64))
        {
            return Err(bad("FileSync event order or stage"));
        }
    }
    Ok(())
}

// 序号 1、2 是启动探测及工作台加载，4 是写入后失败的刷新。
// 3、5、6 分别对应首次创建、另一目标的离线拒绝和关机拒绝。
pub(super) fn check(rows: &[Value], boot: &str) -> Result<u64> {
    if rows.len() != 9
        || boot.len() != 32
        || !boot.bytes().all(|b| b.is_ascii_hexdigit())
        || boot.bytes().all(|b| b == b'0')
    {
        return Err(bad("FileSync command count or boot identity"));
    }
    let id = |n: usize| format!("{boot}:{n}");
    for (i, row) in rows.iter().enumerate() {
        let op = match i {
            0 => Some(3),
            3 => Some(5),
            5 => Some(6),
            _ => None,
        };
        if row["schema"] != "radishroot.command.v1"
            || row["command_id"] != i + 1
            || row.get("operation_id") != Some(&json!(op.map(id)))
            || row["ok"] != op.is_none()
            || row.get("output").is_some() != op.is_none()
            || row.get("error").is_some() != op.is_some()
            || (op.is_some() && row["error"]["kind"] != "service")
        {
            return Err(bad(format!(
                "FileSync command identity or status #{}",
                i + 1
            )));
        }
    }
    let history = &rows[7]["output"];
    let records = history["records"]
        .as_array()
        .ok_or_else(|| bad("FileSync operation list"))?;
    if history["kind"] != "operations" || history["evicted"] != 0 || records.len() != 6 {
        return Err(bad("FileSync missing or extra service operation"));
    }
    let none = json!({"created":false,"written_bytes":0,"may_have_changed":false,"persistence_confirmed":false});
    let bytes = accepted(&rows[0])?;
    for (i, (kind, target)) in [
        ("List", "/data"),
        ("List", "/data"),
        ("CreateText", FIRST),
        ("List", "/data"),
        ("CreateText", SECOND),
        ("Shutdown", "/data"),
    ]
    .into_iter()
    .enumerate()
    {
        let record = &records[i];
        let error = &record["error"];
        let effect = &record["partial_effect"];
        if record["operation_id"] != id(i + 1)
            || record["request_kind"] != kind
            || record["target"] != target
        {
            return Err(bad(format!("FileSync wrong service operation #{}", i + 1)));
        }
        if i < 2 {
            if record["status"] != "Succeeded"
                || record["stage"] != "Complete"
                || record["last_completed"] != "Complete"
                || !record.get("error").is_some_and(Value::is_null)
                || *effect != none
            {
                return Err(bad("FileSync unexpected initial list"));
            }
            continue;
        }
        if record["status"] != "Failed"
            || record["stage"] != error["stage"]
            || record.get("last_completed") != error.get("last_completed")
            || *effect != error["partial_effect"]
            || error["object"] != target
        {
            return Err(bad("FileSync mismatched failure record"));
        }
        if i == 2 {
            let injected = error["cause"]
                .as_str()
                .and_then(|s| {
                    s.strip_prefix("Stream(Error { phase: FileSync, cause: InjectedWrite, offset: ")
                })
                .and_then(|s| s.strip_suffix(" })"))
                .and_then(|s| s.parse::<u64>().ok());
            if error["stage"] != "FileSync"
                || error["code"] != "Io"
                || error["last_completed"] != "Write"
                || injected.is_none()
                || *effect
                    != json!({"created":true,"written_bytes":bytes,"may_have_changed":true,
                    "persistence_confirmed":false,"target_state":"unknown","persistence":"unknown"})
            {
                return Err(bad("FileSync injected failure or partial effects"));
            }
        } else if error["stage"] != "Validate"
            || error["code"] != "Offline"
            || error["cause"] != "Contract(Offline)"
            || !error.get("last_completed").is_some_and(Value::is_null)
            || *effect != none
        {
            return Err(bad("FileSync offline rejection or side effect"));
        }
    }
    for (command, op) in [(0, 2), (3, 4), (5, 5)] {
        if rows[command]["error"]["detail"] != records[op]["error"] {
            return Err(bad("FileSync reply differs from recorded failure"));
        }
    }
    let first = &rows[1]["output"];
    let second = &rows[4]["output"];
    if first["record"] != records[2]
        || second["record"] != records[4]
        || *first != rows[2]["output"]
        || *first != rows[8]["output"]
    {
        return Err(bad("FileSync details or original operation changed"));
    }
    check_events(
        first,
        &[
            ("Validate", "Created"),
            ("Validate", "Validating"),
            ("Mount", "Running"),
            ("Create", "Running"),
            ("Write", "Running"),
            ("FileSync", "Flushing"),
            ("FileSync", "Failed"),
        ],
    )?;
    check_events(
        second,
        &[
            ("Validate", "Created"),
            ("Validate", "Validating"),
            ("Validate", "Failed"),
        ],
    )?;
    let volume = &rows[6]["output"];
    if volume["kind"] != "table"
        || volume["truncated"] != false
        || volume["records"] != json!([["offline", id(3)]])
        || volume["schema"]
            != json!([{"name":"mount_state","type":"string","nullable":true},
                                      {"name":"failure_operation","type":"string","nullable":true}])
    {
        return Err(bad("FileSync volume must retain the original failure"));
    }
    Ok(bytes)
}

// 在通过校验的宿主实际回复副本上逐项破坏证据，不改原始输出。
pub(super) fn counterexamples(rows: &[Value], boot: &str) -> Result<usize> {
    let changes = [
        (0, "/operation_id", json!(format!("{boot}:5"))),
        (0, "/error/detail/partial_effect/written_bytes", json!(0)),
        (1, "/output/record/last_completed", json!("FileSync")),
        (2, "/output/events/0/seq", json!(0)),
        (3, "/error/detail/object", json!(FIRST)),
        (
            4,
            "/output/record/partial_effect/may_have_changed",
            json!(true),
        ),
        (5, "/ok", json!(true)),
        (6, "/output/records/0/1", json!(format!("{boot}:5"))),
        (7, "/output/records/3/request_kind", json!("CreateText")),
        (8, "/output/record/target", json!(SECOND)),
    ];
    for (i, path, value) in &changes {
        let mut changed = rows.to_vec();
        let field = changed[*i]
            .pointer_mut(path)
            .ok_or_else(|| bad(format!("missing fixture field {path}")))?;
        *field = value.clone();
        if check(&changed, boot).is_ok() {
            return Err(bad(format!("FileSync accepted invalid {path}")));
        }
    }
    // 让所有副本一致地谎报持久化成功，验证不能仅靠副本相等。
    let mut changed = rows.to_vec();
    changed.iter_mut().for_each(corrupt);
    if check(&changed, boot).is_ok() {
        return Err(bad("FileSync accepted false persistence"));
    }
    Ok(changes.len() + 1)
}

fn corrupt(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(corrupt),
        Value::Object(o) => {
            if o.get("written_bytes")
                .and_then(Value::as_u64)
                .is_some_and(|n| n > 0)
            {
                o.insert("persistence_confirmed".into(), json!(true));
                o.insert("persistence".into(), json!("confirmed"));
            }
            o.values_mut().for_each(corrupt);
        }
        _ => (),
    }
}
