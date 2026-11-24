use super::{WIDTH, bad, fields, json_lines, number, serial_load};
use crate::{
    error::Result,
    screen::{Ppm, Snapshot},
    vm_workbench::{cases, power},
};
use serde_json::{Value, json};
use std::fs;

fn snapshot(reply: &Value, graphical: bool) -> Result<()> {
    let output = &reply["output"];
    let rows = output["entries"]
        .as_array()
        .ok_or_else(|| bad("T17 history entries"))?;
    if reply["ok"] != true
        || !reply["operation_id"].is_null()
        || output["kind"] != "history"
        || output["evicted"] != 2
        || rows.len() != 100
    {
        return Err(bad("T17 snapshot envelope or eviction count"));
    }
    for (i, row) in rows[..99].iter().enumerate() {
        let expected = if graphical {
            format!("history{}{:02}", " ".repeat(WIDTH - 9), i + 1)
        } else {
            format!("u{}0{:02}", "🍀".repeat(1023), i + 1)
        };
        if expected.len() != WIDTH || row != &json!({"command_id":i+3,"line":expected}) {
            return Err(bad(format!(
                "T17 retained original row {i}, gui={graphical}"
            )));
        }
    }
    let last = if graphical {
        format!("history{}", " ".repeat(WIDTH - 7))
    } else {
        "history".into()
    };
    if rows[99] != json!({"command_id":reply["command_id"],"line":last}) {
        return Err(bad("T17 history self inclusion"));
    }
    Ok(())
}

pub(in crate::vm_workbench) fn validate(
    log: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    mode: &str,
) -> Result<()> {
    cases::live_device(log, true)?;
    for entry in ["com1", "workbench"] {
        let marker = format!("RR:HISTORY:ALLOC entry={entry} pages=101");
        if log.lines().filter(|s| *s == marker).count() != 1 {
            return Err(bad("T17 history page allocation"));
        }
    }
    let gui = json_lines(log, "RR:T10:REPLY ")?;
    let uart = json_lines(log, "RR:CONSOLE:REPLY ")?;
    let recovery = mode == super::RECOVERY;
    let counts = if recovery { (6, 107) } else { (105, 101) };
    if (gui.len(), uart.len()) != counts {
        return Err(bad(format!(
            "T17 reply counts GUI={} UART={}",
            gui.len(),
            uart.len()
        )));
    }
    let mut loads = vec![(&uart, "UnknownCommand")];
    if !recovery {
        loads.push((&gui, "Arguments"));
    }
    for (replies, code) in loads {
        for (i, r) in replies[..101].iter().enumerate() {
            if r["command_id"] != i + 1
                || r["ok"] != false
                || !r["operation_id"].is_null()
                || r["error"] != json!({"kind":"parse","code":code})
            {
                return Err(bad(format!("T17 input reply {}", i + 1)));
            }
        }
    }
    if log
        .lines()
        .filter(|s| s.starts_with("RR:CONSOLE:INPUT_ERROR "))
        .collect::<Vec<_>>()
        != ["RR:CONSOLE:INPUT_ERROR code=Capacity line_discarded=1"; 2]
    {
        return Err(bad("T17 UTF-8 overflow receipts"));
    }
    // 逐个核对 guest 回看的原文，包括满环后最后一项的淘汰计数。
    let edits = json_lines(log, "RR:CONSOLE:EDIT ")?;
    let recalled: Vec<_> = edits.iter().filter(|r| r.get("line").is_some()).collect();
    if recalled.len() != 102 {
        return Err(bad("T17 recalled input count"));
    }
    for (i, edit) in recalled[2..].iter().enumerate() {
        let expected = format!("u{}0{i:02}", "🍀".repeat(1023));
        if edit["line"] != expected
            || edit["cursor"] != WIDTH
            || edit["history_evicted"] != u64::from(i == 99)
        {
            return Err(bad(format!("T17 recalled full COM1 row {i}")));
        }
    }
    let serial_size = if recovery {
        snapshot(&uart[101], false)?;
        for (list, clear1, clear2, tail, explain) in [
            (&gui[0], &gui[1], &gui[2], &gui[3], &gui[4]),
            (&uart[102], &uart[103], &uart[104], &uart[105], &uart[106]),
        ] {
            for cleared in [clear1, clear2] {
                if !cleared["operation_id"].is_null()
                    || cleared["output"] != json!({"kind":"cleared"})
                {
                    return Err(bad("T17 clear receipt"));
                }
            }
            let rows = list["output"]["entries"]
                .as_array()
                .ok_or_else(|| bad("T17 directory page"))?;
            if rows.len() != 200
                || rows[0]["size_bytes"] != 65536
                || list["output"]["more"] != true
                || tail["output"]["more"] != false
                || tail["output"]["entries"].as_array().map(Vec::len) != Some(1)
                || tail["output"]["entries"][0]["name"] != "p200.txt"
                || tail["output"]["entries"][0]["size_bytes"] != 1
            {
                return Err(bad("T17 retained directory cursor"));
            }
            let r = &explain["output"]["record"];
            if r["operation_id"] != list["operation_id"]
                || r["request_kind"] != "List"
                || r["status"] != "Succeeded"
            {
                return Err(bad("T17 original list operation"));
            }
        }
        let id = uart[102]["operation_id"]
            .as_str()
            .ok_or_else(|| bad("T17 COM1 list identity"))?;
        serial_load().len()
            + b"history\rls\rclear\rclear\rls --next\r".len()
            + format!("explain {id}\r").len()
    } else {
        snapshot(&gui[101], true)?;
        if gui[102]["output"] != json!({"kind":"directory","path":"/data"})
            || gui[103]["output"] != json!({"kind":"cleared"})
        {
            return Err(bad("T17 preserved draft cursor or clear"));
        }
        measure(log, boot, snapshots)?;
        serial_load().len()
    };
    let received = log
        .lines()
        .filter_map(|s| s.strip_prefix("RR:CONSOLE:INPUT seq="))
        .map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| bad("T17 COM1 sequence"))?;
    if received.len() != serial_size
        || !received
            .into_iter()
            .enumerate()
            .all(|(i, seq)| seq == i + 1)
    {
        return Err(bad("T17 COM1 receipts"));
    }
    power::validate_request(log, gui.last().unwrap(), "Shutdown")
}

fn measure(log: &str, boot: [u8; 16], snapshots: &[Snapshot]) -> Result<()> {
    let details = json_lines(log, "RR:T10:DETAIL ")?;
    if details.len() != 1
        || details[0]["output"]["kind"] != "preview"
        || details[0]["output"]["encoding"] != "Binary"
        || details[0]["output"]["length"] != 65536
    {
        return Err(bad("T17 live preview"));
    }
    let [_, full, rows, down, bytes, retained] = snapshots else {
        return Err(bad("T17 frame count"));
    };
    for (s, name) in [
        (full, "full-sessions"),
        (rows, "row-limit"),
        (down, "page-down"),
        (bytes, "byte-limit"),
        (retained, "retained-history"),
    ] {
        if s.name != name {
            return Err(bad("T17 frame ordering"));
        }
        let f = fields(&s.frame)?;
        if number(&f, "entries")? != 200
            || number(&f, "details")? != 1
            || number(&f, "resets")? != 0
        {
            return Err(bad("T17 coexisting directory/preview or input reset"));
        }
        if name != "retained-history" && f.get("focus") != Some(&"Input") {
            return Err(bad("T17 input focus"));
        }
    }
    let f = fields(&rows.frame)?;
    let peak = number(&f, "heap_peak")?;
    let live = number(&f, "heap")?;
    let previous_peak = number(&fields(&full.frame)?, "heap_peak")?;
    if peak <= previous_peak || live < WIDTH as u64 * 100 || peak < live || peak > 1048576 {
        return Err(bad("T17 measured heap under load"));
    }
    let a = Ppm::read(&rows.path)?;
    let b = Ppm::read(&down.path)?;
    if (154..450).all(|y| {
        a.pixels[(y * 1440 + 590) * 3..(y * 1440 + 1420) * 3]
            == b.pixels[(y * 1440 + 590) * 3..(y * 1440 + 1420) * 3]
    }) {
        return Err(bad("T17 output did not scroll"));
    }
    // 对照已锁定 10x20.bdf 的完整字形区域。按扫描行计入前景和背景位。
    let row_label = ("Truncated: 512 rows", 0x2317d1b46efaef38u64);
    let byte_label = ("Truncated: 64 KiB", 0xb4e3088adaeaa5a0u64);
    for (s, x, (label, expected)) in [
        (rows, 588, row_label),
        (down, 588, row_label),
        (bytes, 16, byte_label),
        (retained, 16, byte_label),
    ] {
        let image = Ppm::read(&s.path)?;
        let mut mask = 0xcbf29ce484222325u64;
        for y in 536..556 {
            for col in x..x + 10 * label.len() {
                let ink = image.pixel(col, y)? == [134, 89, 27];
                mask = (mask ^ u64::from(ink)).wrapping_mul(0x100000001b3);
            }
        }
        if mask != expected {
            return Err(bad(format!("T17 {} missing {label}", s.name)));
        }
    }
    let original = Ppm::read(&bytes.path)?;
    let old = Ppm::read(&retained.path)?;
    for y in 152..464 {
        let area = (y * 1440 + 16) * 3..(y * 1440 + 1424) * 3;
        if original.pixels[area.clone()] != old.pixels[area] {
            return Err(bad("T17 retained graphical snapshot changed"));
        }
    }
    let report = json!({
        "boot_id": format!("{:032x}",u128::from_be_bytes(boot)),
        "heap_limit": 1048576, "previous_peak": previous_peak,
        "heap_live": live, "heap_peak": peak,
        "history_pages_each":101, "directory_rows":200,
        "preview_bytes":65536, "graphical_snapshot_bytes":409600,
    });
    fs::write(
        rows.path.with_file_name("t17-memory.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| bad(e.to_string()))?,
    )?;
    Ok(())
}
