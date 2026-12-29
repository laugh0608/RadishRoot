//! 逐条核对两个命令空间、共享操作环和图形结果淘汰。关机是首次后续服务请求。
use super::{Result, bad};
use serde_json::{Value, json};

fn success(command: usize, output: Value) -> Value {
    json!({"schema":"radishroot.command.v1","command_id":command,"operation_id":null,"ok":true,"output":output})
}

fn rejection(command: usize, error: Value) -> Value {
    json!({"schema":"radishroot.command.v1","command_id":command,"operation_id":null,"ok":false,"error":error})
}

fn effect() -> Value {
    json!({"created":false,"written_bytes":0,"may_have_changed":false,"persistence_confirmed":false})
}
fn invalid() -> Value {
    json!({"code":"InvalidPath","stage":"Validate","object":null,
        "cause":"Path(OutsideVolume)","last_completed":null,"partial_effect":effect()})
}

pub(super) fn console(rows: &[Value], boot: &str) -> Result<()> {
    if rows.len() != 260 {
        return Err(bad("capacity COM1 command count"));
    }
    for (n, row) in rows[..259].iter().enumerate() {
        let mut expected = rejection(n + 1, json!({"kind":"service","detail":invalid()}));
        expected["operation_id"] = json!(format!("{boot}:{}", n + 3));
        if *row != expected {
            return Err(bad(format!("capacity COM1 refusal #{}", n + 1)));
        }
    }
    let entries = (161..=260)
        .map(|id| json!({"command_id":id,"line":if id==260 {"history"} else {"ls /"}}))
        .collect::<Vec<_>>();
    if rows[259]
        != success(
            260,
            json!({"kind":"history","evicted":160,"entries":entries}),
        )
    {
        return Err(bad("capacity COM1 history bounds"));
    }
    Ok(())
}

fn operations(row: &Value, boot: &str) -> Result<usize> {
    let records = row["output"]["records"]
        .as_array()
        .filter(|r| r.len() == 256)
        .ok_or_else(|| bad("capacity missing retained operations"))?;
    for (offset, record) in records.iter().enumerate() {
        let id = format!("{boot}:{}", offset + 6);
        if *record
            != json!({"operation_id":id,"request_kind":"List","target":null,"status":"Failed",
            "stage":"Validate","last_completed":null,"partial_effect":effect(),"error":invalid()})
        {
            return Err(bad(format!("capacity retained operation {id}")));
        }
    }
    if *row
        != success(
            18,
            json!({"kind":"operations","evicted":5,"records":records}),
        )
    {
        return Err(bad("capacity service eviction count or query identity"));
    }
    // 这组记录仅含 ASCII、整数、布尔和 null。紧凑序列化的数组已超出整个诊断快照上限。
    let bytes = serde_json::to_vec(records)
        .map_err(|e| bad(e.to_string()))?
        .len();
    if bytes <= 65536 {
        return Err(bad("capacity fixture does not establish snapshot overflow"));
    }
    Ok(bytes)
}

fn history(boot: &str) -> Value {
    let mut lines = vec![
        String::from(r#"diagnose export "/data/keep.json""#),
        format!("diagnose export focus.json {boot}:5"),
        format!("diagnose export focus.json {boot}:262"),
    ];
    lines.extend((4..=16).map(|_| "pwd".to_string()));
    lines.extend([
        format!("diagnose export --overwrite keep.json {boot}:261"),
        "operations".into(),
        "history".into(),
    ]);
    let entries = lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| json!({"command_id":i+1,"line":line}))
        .collect::<Vec<_>>();
    success(19, json!({"kind":"history","evicted":0,"entries":entries}))
}

pub(super) fn check(rows: &[Value], uart: &[Value], boot: &str) -> Result<usize> {
    if rows.len() != 20
        || boot.len() != 32
        || !boot.bytes().all(|b| b.is_ascii_hexdigit())
        || boot.bytes().all(|b| b == b'0')
    {
        return Err(bad("capacity command count or boot identity"));
    }
    console(uart, boot)?;
    let mut power = success(
        20,
        json!({"kind":"power-prepared","action":"Shutdown","power_completed":false}),
    );
    power["operation_id"] = json!(format!("{boot}:262"));
    for (command, expected) in [
        (
            1,
            rejection(1, json!({"kind":"ResourceLimit","evicted_results":0})),
        ),
        (
            2,
            rejection(2, json!({"kind":"OperationEvicted","evicted":5})),
        ),
        (
            3,
            rejection(3, json!({"kind":"OperationUnavailable","evicted":5})),
        ),
        (
            17,
            rejection(17, json!({"kind":"ResourceLimit","evicted_results":1})),
        ),
        (19, history(boot)),
        (20, power),
    ] {
        if rows[command - 1] != expected {
            return Err(bad(format!("capacity graphical reply #{command}")));
        }
    }
    for n in 4..=16 {
        if rows[n - 1] != success(n, json!({"kind":"directory","path":"/data"})) {
            return Err(bad("capacity non-service result padding"));
        }
    }
    operations(&rows[17], boot)
}

pub(super) fn counterexamples(rows: &[Value], uart: &[Value], boot: &str) -> Result<usize> {
    // 用真实宿主输出做变异，分别覆盖身份、快照、历史和持久化边界。
    let changes = [
        (false, 0, "/operation_id", json!(format!("{boot}:262"))),
        (false, 0, "/error/evicted_results", json!(5)),
        (false, 1, "/error/kind", json!("OperationUnavailable")),
        (false, 1, "/error/evicted", json!(160)),
        (false, 2, "/error/kind", json!("OperationEvicted")),
        (false, 3, "/command_id", json!(5)),
        (false, 16, "/error/evicted_results", json!(0)),
        (false, 16, "/ok", json!(true)),
        (false, 17, "/output/evicted", json!(3)),
        (
            false,
            17,
            "/output/records/0/operation_id",
            json!(format!("{boot}:5")),
        ),
        (
            false,
            17,
            "/output/records/255/request_kind",
            json!("OverwriteText"),
        ),
        (
            false,
            17,
            "/output/records/100/partial_effect/written_bytes",
            json!(1),
        ),
        (false, 18, "/output/entries/0/line", json!("ls /")),
        (
            false,
            18,
            "/output/entries/16/line",
            json!(format!("diagnose export keep.json {boot}:261")),
        ),
        (false, 18, "/output/evicted", json!(3)),
        (false, 19, "/operation_id", json!(format!("{boot}:263"))),
        (false, 19, "/output/power_completed", json!(true)),
        (true, 0, "/operation_id", json!(format!("{boot}:1"))),
        (
            true,
            258,
            "/error/detail/partial_effect/may_have_changed",
            json!(true),
        ),
        (true, 259, "/output/evicted", json!(5)),
        (true, 259, "/output/entries/0/command_id", json!(160)),
    ];
    let (mut gui, mut serial) = (rows.to_vec(), uart.to_vec());
    for (com, index, path, value) in &changes {
        let list = if *com { &mut serial } else { &mut gui };
        let slot = list[*index]
            .pointer_mut(path)
            .ok_or_else(|| bad(format!("capacity missing fixture {path}")))?;
        let old = std::mem::replace(slot, value.clone());
        if check(&gui, &serial, boot).is_ok() {
            return Err(bad(format!("capacity accepted changed {path}")));
        }
        let list = if *com { &mut serial } else { &mut gui };
        *list[*index].pointer_mut(path).unwrap() = old;
    }
    Ok(changes.len())
}
