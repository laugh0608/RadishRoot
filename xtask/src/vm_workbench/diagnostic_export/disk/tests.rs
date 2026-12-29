use super::*;

const BOOT: &str = "0123456789abcdef0123456789abcdef";

// 合成对照固定操作及事件，避免从待验收的内核渲染器生成预期。
fn fixture(runtime: &str, original: Option<usize>) -> Vec<u8> {
    let mut rows = vec![json!({
        "operation_id":format!("{BOOT}:1"), "request_kind":"List",
        "stage":"Complete", "status":"Succeeded"
    })];
    if let Some(len) = original {
        rows.push(json!({
            "operation_id":format!("{BOOT}:2"), "request_kind":"CreateText",
            "target":"/data/new report.json", "stage":"Complete", "status":"Succeeded", "error":null,
            "partial_effect":{"created":true,"written_bytes":len,"persistence_confirmed":true}
        }));
        for (seq, name) in [(3, "keep.json"), (4, "replace.json")] {
            rows.push(json!({
                "operation_id":format!("{BOOT}:{seq}"), "request_kind":"CreateText",
                "target":format!("/data/{name}"), "stage":"Create", "status":"Failed",
                "error":{"code":"AlreadyExists","stage":"Create"},
                "partial_effect":{"written_bytes":0,"may_have_changed":false}
            }));
        }
    }
    let events: Vec<_> = rows.iter().enumerate().map(|(idx, op)| json!({
        "operation_id":op["operation_id"], "sequence":idx+1, "stage":op["stage"], "status":op["status"]
    })).collect();
    let session = json!({
        "boot_id":BOOT,"runtime":runtime,"version":env!("CARGO_PKG_VERSION"),
        "focus_operation_id":null, "export_operation_id":format!("{BOOT}:{}",rows.len()+1)
    });
    let scope = json!({"generation":u8::from(original.is_some()),"contents_included":false,"sampled_before_export":true});
    let devices = if runtime == "kernel" {
        r#""memory":{"scopes":[
            {"name":"usable-frames","total_bytes":4096,"tracked_bytes":2048,"allocated_bytes":1024},
            {"name":"heap","total_bytes":256,"tracked_bytes":256,"allocated_bytes":128}]},
            "disks":[{"read_only":false,"flush_support":true}],
            "volumes":[{"id":"0123456789abcdef0123456789abcdef","read_only":false,"flush_support":true,"mount_state":"ready","failure_operation_id":null}]"#
    } else {
        r#""memory":null,"disks":[],"volumes":[{"id":"0123456789abcdef0123456789abcdef"}]"#
    };
    let operations = json!({"complete":true,"evicted":0,"records":rows});
    let events = json!({"complete":true,"evicted":0,"records":events});
    format!(
        r#"{{"schema":{{"name":"radishroot.diagnostic","version":1}},"session":{session},{devices},"operations":{operations},"events":{events},"scope":{scope}}}"#
    ).into_bytes()
}

fn facts(first: &[u8], second: &[u8]) -> ExportFacts {
    let expected: Value = serde_json::from_slice(&fixture("host", Some(first.len()))).unwrap();
    ExportFacts {
        boot: BOOT.into(),
        volume: BOOT.into(),
        history: expected["operations"]["records"]
            .as_array()
            .unwrap()
            .clone(),
        created: (format!("{BOOT}:2"), first.len() as u64),
        replaced: (format!("{BOOT}:5"), second.len() as u64),
    }
}

#[test]
fn paths_fsck_and_cancelled_bytes_are_independent_checks() {
    let paths = "::/new report.json\n::/replace.json\n::/keep.json\n";
    check_listing(paths, "0\n", KEEP).unwrap();
    assert!(check_listing(paths, "1\n", KEEP).is_err());
    assert!(check_listing(paths, "0\n", REPLACE).is_err());
    for changed in [
        paths.replace("::/keep.json\n", ""),
        paths.replace("new report", "newreport"),
        format!("{paths}::/keep.json\n"),
        format!("{paths}::/other\n"),
    ] {
        assert!(check_listing(&changed, "0", KEEP).is_err());
    }
}

#[test]
fn synthetic_guest_and_host_reports_cannot_substitute_for_each_other() {
    for mode in ["kernel", "host"] {
        let first = fixture(mode, None);
        let second = fixture(mode, Some(first.len()));
        let expected = facts(&first, &second);
        check_pair(&expected, &first, &second, mode).unwrap();
        let other = if mode == "host" { "kernel" } else { "host" };
        assert!(check_pair(&expected, &first, &second, other).is_err());
        assert!(check_pair(&expected, &second, &first, mode).is_err());
        let mut wrong = facts(&first, &second);
        wrong.replaced.1 += 1;
        assert!(check_pair(&wrong, &first, &second, mode).is_err());
        let mut wrong = facts(&first, &second);
        wrong.created.0 = wrong.replaced.0.clone();
        assert!(check_pair(&wrong, &first, &second, mode).is_err());
        let mut wrong = facts(&first, &second);
        wrong.volume = "00000000000000000000000000000001".into();
        assert!(check_pair(&wrong, &first, &second, mode).is_err());
        let mut wrong = facts(&first, &second);
        wrong.history[0]["stage"] = json!("Mount");
        assert!(check_pair(&wrong, &first, &second, mode).is_err());
    }
}

#[test]
fn redigested_invalid_snapshot_still_fails() {
    let first = fixture("host", None);
    let second = String::from_utf8(fixture("host", Some(first.len()))).unwrap();
    let valid = second.as_bytes();
    reports(&facts(&first, valid), &first, valid).unwrap();
    for (old, new) in [
        (
            "\"memory\":null,\"disks\":[]",
            "\"disks\":[],\"memory\":null",
        ),
        ("\"memory\":null", "\"memory\":null,\"memory\":null"),
        ("\"disks\":[]", "\"disks\":[{}]"),
        (
            "\"sampled_before_export\":true",
            "\"sampled_before_export\":false",
        ),
        ("\"contents_included\":false", "\"contents_included\":true"),
        ("\"generation\":1", "\"generation\":2"),
        ("\"complete\":true", "\"complete\":false"),
        ("\"sequence\":3", "\"sequence\":30"),
        ("\"written_bytes\":0", "\"written_bytes\":1"),
        (
            "\"persistence_confirmed\":true",
            "\"persistence_confirmed\":false",
        ),
        ("\"status\":\"Failed\"", "\"status\":\"Succeeded\""),
        ("keep.json", "replace.json"),
        ("AlreadyExists", "ReadOnly"),
        ("\"request_kind\":\"List\"", "\"request_kind\":\"Read\""),
        (
            "\"error\":null",
            r#""error":null,"contents":"A2-cancel-must-preserve-this""#,
        ),
        (":4\"", ":5\""),
        (BOOT, "0123456789abcdef0123456789abcde0"),
    ] {
        let modified = second.replacen(old, new, 1);
        assert_ne!(modified, second);
        let bytes = modified.as_bytes();
        assert!(
            reports(&facts(&first, bytes), &first, bytes).is_err(),
            "{old}"
        );
    }
    for bytes in [
        vec![0xff],
        vec![b' '; 65537],
        format!("{second}{{}}").into_bytes(),
    ] {
        assert!(reports(&facts(&first, &bytes), &first, &bytes).is_err());
    }
}
