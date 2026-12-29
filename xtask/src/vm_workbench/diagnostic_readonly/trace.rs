//! 冻结命令与服务身份。预检拒绝和指针取消均不得占用任何一个编号。
use super::{Result, bad};
use serde_json::{Value, json};

pub(super) fn check(rows: &[Value], boot: &str) -> Result<()> {
    if rows.len() != 6
        || boot.len() != 32
        || !boot.bytes().all(|b| b.is_ascii_hexdigit())
        || boot.bytes().all(|b| b == b'0')
    {
        return Err(bad("readonly reply count or boot identity"));
    }
    let id = |n: u8| format!("{boot}:{n}");
    for (i, row) in rows.iter().enumerate() {
        let op = match i {
            0 => Some(id(3)),
            5 => Some(id(4)),
            _ => None,
        };
        if row["schema"] != "radishroot.command.v1"
            || row["command_id"] != i + 1
            || row.get("operation_id") != Some(&json!(op))
            || row["ok"] != (i != 0)
            || row.get("output").is_some() != (i != 0)
            || row.get("error").is_some() != (i == 0)
        {
            return Err(bad(format!(
                "readonly command identity or result #{}",
                i + 1
            )));
        }
    }
    let target = "/data/readonly.json";
    let none = json!({"created":false,"written_bytes":0,"may_have_changed":false,"persistence_confirmed":false});
    let error = json!({"code":"ReadOnly","stage":"Validate","object":target,"cause":"Contract(ReadOnly)",
                     "last_completed":null,"partial_effect":none});
    if rows[0]["error"] != json!({"kind":"service","detail":error}) {
        return Err(bad("readonly rejection or partial effects"));
    }
    let denied = json!({"operation_id":id(3),"request_kind":"CreateText","target":target,
        "status":"Failed","stage":"Validate","last_completed":null,"partial_effect":none,"error":error});
    let explanation = json!({"kind":"explanation","events_evicted":0,"record":denied,
        "events":[{"seq":13,"stage":"Validate","status":"Created"},
                  {"seq":14,"stage":"Validate","status":"Validating"},
                  {"seq":15,"stage":"Validate","status":"Failed"}]});
    if rows[1]["output"] != explanation || rows[2]["output"] != explanation {
        return Err(bad(
            "readonly details or explain must identify the rejected export",
        ));
    }
    if rows[3]["output"]
        != json!({"kind":"table","truncated":false,"schema":[
        {"name":"read_only","type":"bool","nullable":false},
        {"name":"mount_state","type":"string","nullable":true},
        {"name":"failure_operation","type":"string","nullable":true}],"records":[[true,"ready",null]]})
    {
        return Err(bad(
            "readonly volume must stay ready without a failure operation",
        ));
    }
    let list = |n| {
        json!({"operation_id":id(n),"request_kind":"List","target":"/data",
        "status":"Succeeded","stage":"Complete","last_completed":"Complete","partial_effect":none,"error":null})
    };
    if rows[4]["output"]
        != json!({"kind":"operations","evicted":0,"records":[list(1),list(2),denied]})
    {
        return Err(bad(
            "readonly unexpected request, refresh or history mutation",
        ));
    }
    if rows[5]["output"]
        != json!({"kind":"power-prepared","action":"Shutdown","power_completed":false})
    {
        return Err(bad("readonly expected shutdown preparation only"));
    }
    Ok(())
}

pub(super) fn counterexamples(rows: &[Value], boot: &str) -> Result<usize> {
    let changes = [
        (0, "/command_id", json!(2)),
        (0, "/operation_id", json!(format!("{boot}:4"))),
        (0, "/error/detail/code", json!("Offline")),
        (0, "/error/detail/partial_effect/written_bytes", json!(1)),
        (1, "/output/record/operation_id", json!(format!("{boot}:2"))),
        (2, "/output/events/2/status", json!("Succeeded")),
        (3, "/output/records/0/0", json!(false)),
        (3, "/output/records/0/2", json!(format!("{boot}:3"))),
        (4, "/output/records/2/target", json!("/data/keep.json")),
        (
            4,
            "/output/records/2/partial_effect/may_have_changed",
            json!(true),
        ),
        (5, "/operation_id", json!(format!("{boot}:5"))),
        (5, "/output/power_completed", json!(true)),
    ];
    for (i, path, value) in &changes {
        let mut changed = rows.to_vec();
        *changed[*i]
            .pointer_mut(path)
            .ok_or_else(|| bad(format!("readonly missing fixture {path}")))? = value.clone();
        if check(&changed, boot).is_ok() {
            return Err(bad(format!("readonly accepted invalid {path}")));
        }
    }
    Ok(changes.len())
}
