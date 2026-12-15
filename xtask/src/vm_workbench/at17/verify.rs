//! 按命令、操作和目录代次重建每轮的已提交结果与资源采样。
use super::{COPY, LENGTH, OPERATIONS, READ_REMOVE, ROUNDS, quiet_ticks};
use crate::{
    error::Result,
    vm_workbench::{bad, cases, copy_progress, fields, json_lines, number, power},
};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

const RECORDS: usize = 256;
// 每轮 Copy、自动 List、Read、Remove、自动 List 共五笔。第 53 轮前已有完整的 256 笔循环历史。
const STEADY_FIRST: usize = RECORDS.div_ceil(5) + 1;

pub(in crate::vm_workbench) fn validate(dir: &Path, log: &str, boot: [u8; 16]) -> Result<()> {
    cases::live_device(log, false)?;
    let replies = json_lines(log, "RR:CONSOLE:REPLY ")?;
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let expected_len = ROUNDS * (COPY.len() + READ_REMOVE.len()) + OPERATIONS.len();
    let receipts = log
        .lines()
        .filter_map(|l| l.strip_prefix("RR:CONSOLE:INPUT seq="))
        .map(str::parse::<usize>);
    if !receipts.eq((1..=expected_len).map(Ok)) || replies.len() != ROUNDS * 3 + 1 {
        return Err(bad("AT17 COM1 receipts or reply count"));
    }
    let files = copy_progress::fixture(LENGTH, false);
    let mut hex = String::with_capacity(LENGTH * 2);
    for byte in &files[0].bytes {
        write!(hex, "{byte:02x}").expect("String writes are infallible");
    }
    let expected_read =
        json!({"kind":"bytes","offset":0,"length":LENGTH,"eof":true,"hex":hex,"text":null});
    let expected_remove = json!({"kind":"removed","path":"/data/clone.bin"});
    verify_directory_queries(log)?;
    let mut settled = BTreeMap::new();
    for line in log.lines().filter(|l| l.starts_with("RR:T10:FRAME ")) {
        let f = fields(line)?;
        if number(&f, "pending")? == 0
            && number(&f, "copy_operation")? == 0
            && number(&f, "list_ok")? == 1
        {
            settled.entry(number(&f, "list_generation")?).or_insert(f);
        }
    }
    let baseline = settled
        .get(&0)
        .ok_or_else(|| bad("AT17 no initial directory"))?;
    let frame_bytes = number(baseline, "frame_bytes")?;
    let mut samples = Vec::with_capacity(ROUNDS);
    let mut heap_plateau = None;
    let (round_commands, _) = replies[..ROUNDS * 3].as_chunks::<3>();
    for (index, [copy, read, rm]) in round_commands.iter().enumerate() {
        let round = index + 1;
        let op = index * 5 + 3;
        for (n, (reply, sequence)) in [(copy, op), (read, op + 2), (rm, op + 3)]
            .into_iter()
            .enumerate()
        {
            if reply["ok"] != true
                || reply["command_id"] != index * 3 + n + 1
                || reply["operation_id"] != format!("{boot}:{sequence}")
            {
                return Err(bad(format!(
                    "AT17 round {round} unexpected command or operation {sequence}"
                )));
            }
        }
        let generation = round as u64 * 2;
        let out = &copy["output"];
        if out["kind"] != "copied"
            || out["overwritten"] != false
            || out["bytes"] != LENGTH
            || out["source"] != "/data/source.bin"
            || out["reference"]["path"] != "/data/clone.bin"
            || out["reference"]["boot_id"] != boot
            || out["reference"]["generation"] != generation - 1
            || read["output"] != expected_read
            || rm["output"] != expected_remove
        {
            return Err(bad(format!("AT17 round {round} file outcomes")));
        }
        for (list_generation, entries, change) in [(generation - 1, 2, op), (generation, 1, op + 3)]
        {
            let f = settled
                .get(&list_generation)
                .ok_or_else(|| bad(format!("AT17 missing settled directory {list_generation}")))?;
            if number(f, "entries")? != entries
                || number(f, "change")? != change as u64
                || f.get("update") != Some(&"refreshed")
                || number(f, "frame_bytes")? != frame_bytes
            {
                return Err(bad(format!(
                    "AT17 round {round} directory or frame allocation"
                )));
            }
        }
        let f = &settled[&generation];
        let heap = number(f, "heap")?;
        if round >= STEADY_FIRST && heap != *heap_plateau.get_or_insert(heap) {
            return Err(bad(format!(
                "AT17 round {round} retained heap {heap} differs from settled {heap_plateau:?}"
            )));
        }
        samples.push(json!({
            "round": round, "copy_operation": op, "read_operation": op + 2, "remove_operation": op + 3,
            "list_generation": generation, "frame": number(f, "generation")?,
            "heap_bytes": heap, "heap_peak_bytes": number(f, "heap_peak")?,
            "frame_bytes": frame_bytes, "pending": number(f, "pending")?,
            "copy_operation_after_delete": number(f, "copy_operation")?,
        }));
    }
    let operations = &replies[ROUNDS * 3];
    let count = 2 + ROUNDS * 5;
    let retained = operations["output"]["records"]
        .as_array()
        .ok_or_else(|| bad("AT17 missing operation history"))?;
    if operations["command_id"] != ROUNDS * 3 + 1
        || operations["ok"] != true
        || !operations["operation_id"].is_null()
        || operations["output"]["evicted"] != count - RECORDS
        || retained.len() != RECORDS
        || retained.iter().enumerate().any(|(i, r)| {
            r["operation_id"] != format!("{boot}:{}", count - RECORDS + i + 1)
                || r["status"] != "Succeeded"
        })
    {
        return Err(bad(
            "AT17 unexpected retained, unfinished or hidden operation",
        ));
    }
    let last = &settled[&(ROUNDS as u64 * 2)];
    let ticks = quiet_ticks(log, number(last, "generation")?)?;
    if ticks.len() < 2 || ticks.windows(2).any(|t| t[0] >= t[1]) {
        return Err(bad("AT17 missing quiescent ticks"));
    }
    let gui = json_lines(log, "RR:T10:REPLY ")?;
    let [shutdown] = gui.as_slice() else {
        return Err(bad("AT17 GUI shutdown count"));
    };
    if shutdown["operation_id"] != format!("{boot}:{}", count + 1) {
        return Err(bad("AT17 unexpected operation before shutdown"));
    }
    power::validate_request(log, shutdown, "Shutdown")?;
    let report = json!({
        "boot_id": boot, "bytes_per_copy": LENGTH, "rounds": samples,
        "baseline_heap_bytes": number(baseline, "heap")?,
        "steady_first_round": STEADY_FIRST, "steady_heap_bytes": heap_plateau,
        "retained_operations": RECORDS, "evicted_operations": count - RECORDS, "final_idle_ticks": ticks,
    });
    fs::write(
        dir.join("at17-cycles.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| bad(e.to_string()))?,
    )?;
    Ok(())
}

fn verify_directory_queries(log: &str) -> Result<()> {
    let pages = log
        .lines()
        .filter(|line| line.starts_with("RR:T11:PAGE "))
        .map(fields)
        .collect::<Result<Vec<_>>>()?;
    if pages.len() != 1 + ROUNDS * 2 {
        return Err(bad("AT17 unexpected directory query count"));
    }
    for (generation, page) in pages.iter().enumerate() {
        let query = match generation {
            0 => 2,
            odd if odd % 2 == 1 => 4 + odd / 2 * 5,
            even => 2 + even / 2 * 5,
        };
        let source = if generation == 0 { 0 } else { query - 1 };
        if number(page, "ok")? != 1
            || number(page, "generation")? != generation as u64
            || number(page, "query")? != query as u64
            || number(page, "source")? != source as u64
        {
            return Err(bad(format!(
                "AT17 directory generation {generation} query or originating operation"
            )));
        }
    }
    Ok(())
}
