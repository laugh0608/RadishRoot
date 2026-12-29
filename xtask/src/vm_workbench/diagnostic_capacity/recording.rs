//! 对照 COM1 编辑、提交回执、图形结果和采样帧，禁止在两端交错造数。
use super::{Result, Snapshot, bad, json_lines, scenario, trace};
use serde_json::Value;

pub(super) fn script() -> Vec<u8> {
    let mut input = format!("{}\r", scenario::INVALID).repeat(scenario::LOAD);
    input.push_str("history\r");
    input.into_bytes()
}

fn receipts(output: &str, input: &[u8]) -> Result<()> {
    let mut lines = output
        .lines()
        .filter_map(|s| s.strip_prefix("RR:CONSOLE:"))
        .filter(|s| !s.starts_with("READY "));
    let mut cursor = 0;
    for (i, &c) in input.iter().enumerate() {
        let seq = i + 1;
        let action = lines
            .next()
            .ok_or_else(|| bad("capacity missing console action"))?;
        if c == b'\r' {
            if !action.starts_with("REPLY ") {
                return Err(bad("capacity missing console submission"));
            }
            cursor = 0;
        } else {
            cursor += 1;
            if action != format!(r#"EDIT {{"seq":{seq},"cursor":{cursor},"insert_scalar":{c}}}"#) {
                return Err(bad(format!("capacity COM1 edit {seq}")));
            }
        }
        if lines.next() != Some(format!("INPUT seq={seq}").as_str()) {
            return Err(bad(format!("capacity COM1 receipt {seq}")));
        }
    }
    if lines.next().is_some() {
        return Err(bad("capacity extra console activity"));
    }
    Ok(())
}

pub(super) fn console(output: &str, boot: &str) -> Result<Vec<Value>> {
    let markers = [
        "RR:T08:",
        "RR:CONSOLE:READY ",
        "RR:T07:ENTER ",
        "RR:T07:INJECT ",
        "RR:T10:INJECTION ",
        "RR:T11:PAGE ",
        "RR:T11:ITEM ",
    ];
    let initial = format!(
        "RR:T08:DEFAULT entries=1 more=0 readonly=0 generation=0 operation=1 boot_id={boot}"
    );
    let ready = format!("RR:CONSOLE:READY boot_id={boot} line_bytes=4096 history=100 cwd=/data");
    if !output
        .lines()
        .filter(|s| markers.iter().any(|p| s.starts_with(p)))
        .eq([
            initial.as_str(),
            "RR:T08:AVAILABLE generation=0 state=Ready",
            ready.as_str(),
            "RR:T07:ENTER case=normal",
            "RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=1",
            "RR:T11:ITEM query=2 name=6b6565702e6a736f6e",
        ])
    {
        return Err(bad("capacity startup, listing or injection"));
    }
    receipts(output, &script())?;
    let replies = json_lines(output, "RR:CONSOLE:REPLY ")?;
    trace::console(&replies, boot)?;
    Ok(replies)
}

pub(super) fn order(output: &str, snapshots: &[Snapshot]) -> Result<()> {
    let expected = [0, 0, 1, 2, 3, 16, 17, 18, 19];
    let input_len = script().len();
    let mut frames = 0;
    let mut commands = 0;
    let mut receipts = 0;
    for line in output.lines() {
        if line.starts_with("RR:CONSOLE:INPUT ") {
            if frames != 1 || commands != 0 {
                return Err(bad("capacity prefill mixed with graphical commands"));
            }
            receipts += 1;
        }
        if receipts != input_len && line.starts_with("RR:T10:STEP button ") {
            return Err(bad("capacity export started before COM1 completed"));
        }
        if line.starts_with("RR:T10:REPLY ") {
            commands += 1;
        }
        if snapshots.get(frames).is_some_and(|s| s.frame == line) {
            if expected.get(frames) != Some(&commands) || (frames != 0 && receipts != input_len) {
                return Err(bad("capacity command order at screenshot"));
            }
            frames += 1;
        }
    }
    if frames != expected.len() || commands != 20 {
        return Err(bad("capacity missing frames or commands"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_missing_or_wrong_uart_edits_and_receipts() {
        let valid = "RR:CONSOLE:EDIT {\"seq\":1,\"cursor\":1,\"insert_scalar\":97}\nRR:CONSOLE:INPUT seq=1\nRR:CONSOLE:REPLY {}\nRR:CONSOLE:INPUT seq=2\n";
        receipts(valid, b"a\r").unwrap();
        for (from, to) in [
            ("seq=1", "seq=2"),
            ("97", "98"),
            ("REPLY", "TRANSPORT"),
            ("cursor\":1", "cursor\":2"),
        ] {
            assert!(receipts(&valid.replace(from, to), b"a\r").is_err());
        }
        assert!(receipts(valid, b"a").is_err());
    }
}
