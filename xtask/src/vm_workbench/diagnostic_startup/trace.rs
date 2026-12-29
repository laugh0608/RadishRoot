//! 每次启动独立校验 8 条命令回复与 4 个服务操作。详情和查询不应占用服务编号。
use super::{Case, Result, bad};
use serde_json::{Value, json};

pub(super) fn cause(case: Case) -> &'static str {
    match case {
        Case::NoVolume => "Gpt(Invalid { primary: HeaderCrc, backup: HeaderCrc })",
        Case::MountFailure => "Fat(Corrupt)",
        _ => unreachable!("not a startup scenario"),
    }
}

pub(super) fn first_id(case: Case, rows: &[Value], boot: &str) -> Result<String> {
    // 无卷从文件区详情取原 ID，有卷时从 volumes 的 failure_operation 取。
    let observed = match case {
        Case::NoVolume => rows
            .get(1)
            .and_then(|v| v.pointer("/output/record/operation_id")),
        Case::MountFailure => rows.get(5).and_then(|v| v.pointer("/output/records/0/2")),
        _ => None,
    };
    let first = format!("{boot}:1");
    if observed.and_then(Value::as_str) != Some(&first) {
        return Err(bad("startup failure identity missing or changed"));
    }
    Ok(first)
}

pub(super) fn check(case: Case, rows: &[Value], boot: &str) -> Result<()> {
    if rows.len() != 8
        || boot.len() != 32
        || !boot.bytes().all(|b| b.is_ascii_hexdigit())
        || boot.bytes().all(|b| b == b'0')
    {
        return Err(bad("startup command count or boot identity"));
    }
    let first = first_id(case, rows, boot)?;
    let id = |n: u8| format!("{boot}:{n}");
    let none = json!({"created":false,"written_bytes":0,"may_have_changed":false,"persistence_confirmed":false});
    let failed = |n, kind: &str, target: &str| {
        let (stage, last, code, why) = if n == 1 {
            ("Mount", Some("Validate"), "Corrupt", cause(case))
        } else {
            ("Validate", None, "Offline", "Contract(Offline)")
        };
        json!({"operation_id":id(n),"request_kind":kind,"target":target,"stage":stage,
            "status":"Failed","last_completed":last,"partial_effect":none,
            "error":{"code":code,"stage":stage,"object":target,"cause":why,
                     "last_completed":last,"partial_effect":none}})
    };
    let original = failed(1, "List", "/data");
    let listing = failed(2, "List", "/data");
    let export = failed(3, "CreateText", "/data/startup.json");
    let shutdown = failed(4, "Shutdown", "/data");
    let startup = json!({"kind":"explanation","events_evicted":0,"record":original,"events":[
        {"seq":1,"stage":"Validate","status":"Created"},
        {"seq":2,"stage":"Validate","status":"Validating"},
        {"seq":3,"stage":"Mount","status":"Running"},
        {"seq":4,"stage":"Mount","status":"Failed"}]});
    let rejection = json!({"kind":"explanation","events_evicted":0,"record":export,"events":[
        {"seq":8,"stage":"Validate","status":"Created"},
        {"seq":9,"stage":"Validate","status":"Validating"},
        {"seq":10,"stage":"Validate","status":"Failed"}]});
    let records = if case == Case::NoVolume {
        json!([])
    } else {
        json!([[false, "offline", first]])
    };
    let volumes = json!({"kind":"table","truncated":false,"schema":[
        {"name":"read_only","type":"bool","nullable":false},
        {"name":"mount_state","type":"string","nullable":true},
        {"name":"failure_operation","type":"string","nullable":true}],"records":records});
    let history =
        json!({"kind":"operations","evicted":0,"records":[original,listing,export,shutdown]});
    let success = |cmd: u8, output: &Value| {
        json!({"schema":"radishroot.command.v1",
        "command_id":cmd,"operation_id":null,"ok":true,"output":output})
    };
    let denied = |cmd: u8, record: &Value| {
        json!({"schema":"radishroot.command.v1",
        "command_id":cmd,"operation_id":record["operation_id"],"ok":false,
        "error":{"kind":"service","detail":record["error"]}})
    };
    let file = if case == Case::NoVolume {
        &startup
    } else {
        &rejection
    };
    let expected = [
        denied(1, &export),
        success(2, file),
        success(3, &rejection),
        success(4, &rejection),
        denied(5, &shutdown),
        success(6, &volumes),
        success(7, &history),
        success(8, &startup),
    ];
    for (i, (got, want)) in rows.iter().zip(expected).enumerate() {
        if *got != want {
            return Err(bad(format!(
                "{} unexpected startup command #{}",
                case.prefix(),
                i + 1
            )));
        }
    }
    Ok(())
}

pub(super) fn counterexamples(case: Case, rows: &[Value], boot: &str) -> Result<usize> {
    let other = if case == Case::NoVolume {
        Case::MountFailure
    } else {
        Case::NoVolume
    };
    let wrong = if case == Case::NoVolume { 3 } else { 1 };
    let changes = [
        (0, "/operation_id", json!(format!("{boot}:2"))),
        (0, "/error/detail/code", json!("ReadOnly")),
        (0, "/error/detail/partial_effect/written_bytes", json!(1)),
        (
            1,
            "/output/record/operation_id",
            json!(format!("{boot}:{wrong}")),
        ),
        (2, "/output/record/operation_id", json!(format!("{boot}:1"))),
        (3, "/output/record/target", json!("/data")),
        (4, "/ok", json!(true)),
        (
            4,
            "/error/detail/partial_effect/may_have_changed",
            json!(true),
        ),
        (
            5,
            "/output/records",
            json!([[false, "offline", format!("{boot}:3")]]),
        ),
        (6, "/output/records/1/stage", json!("Mount")),
        (6, "/output/records/0/error/cause", json!(cause(other))),
        (6, "/output/evicted", json!(1)),
        (7, "/command_id", json!(7)),
        (7, "/output/events/3/status", json!("Succeeded")),
        (
            7,
            "/output/record/operation_id",
            json!("ffffffffffffffffffffffffffffffff:1"),
        ),
    ];
    for (i, path, value) in &changes {
        let mut changed = rows.to_vec();
        *changed[*i]
            .pointer_mut(path)
            .ok_or_else(|| bad(format!("startup fixture missing {path}")))? = value.clone();
        if check(case, &changed, boot).is_ok() {
            return Err(bad(format!("startup accepted changed {path}")));
        }
    }
    Ok(changes.len())
}
