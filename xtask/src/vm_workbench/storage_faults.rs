//! AT15：普通内核在独立坏盘副本上保留双端诊断，结束后独立校验数据盘。
use super::{Session, Snapshot, bad, cases, fields, json_lines, number, read_serial};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage::{self, GptFault},
};
use serde_json::{Value, json};
use std::{path::Path, thread, time::Duration};

pub(super) const PRIMARY: &str = "t23-primary-gpt";
pub(super) const BOTH: &str = "t23-both-gpt";
const FAT: &str = "t23-invalid-fat";
const SEED: &[u8] = b"T23 storage diagnosis fixture\n";
const DISK: &str = "11111111222233438444555555555555";
const VOLUME: &str = "78563412341234428234123456789abc";

pub(super) fn is_case(mode: &str) -> bool {
    matches!(mode, PRIMARY | BOTH | FAT)
}

pub(crate) fn execute(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let seed = vm_storage::clone_sparse(source, runner)?;
    let fat_check = |mode| FatCheck {
        mode,
        files: vec![Expected {
            id: "seed",
            path: "seed.txt".into(),
            bytes: SEED.into(),
        }],
        directories: vec![],
    };
    vm_fat::tools_with_files(context, runner, manifest, &seed, fat_check("prepare"))?;

    for (mode, gpt_fault) in [
        (PRIMARY, Some(GptFault::Primary)),
        (BOTH, Some(GptFault::Both)),
        (FAT, None),
    ] {
        let data = vm_storage::clone_sparse(&seed, runner)?;
        if let Some(fault) = gpt_fault {
            vm_storage::corrupt_gpt(&seed, &data, fault)?;
        } else {
            vm_fat::corrupt_sector_size(&data, manifest)?;
            vm_fat::outside_unchanged(&seed, &data, manifest)?;
        }
        let before = vm_fat::sha(&data, runner)?;
        // 只读导出两种 GPT 故障盘，避免引导在内核探测前恢复主表。
        let readonly = gpt_fault.is_some();
        vm::boot_workbench(runner, manifest, machine, source, &data, readonly, mode)?;
        let after = vm_fat::sha(&data, runner)?;
        if before != after {
            return Err(bad(format!("AT15 {mode} DATA changed")));
        }
        if mode == PRIMARY {
            vm_fat::tools_with_files(context, runner, manifest, &data, fat_check("verify"))?;
        }
        runner.record(&format!(
            "at15_case={mode} export_readonly={} sha256_before={before} sha256_after={after}",
            u8::from(readonly)
        ))?;
    }
    runner.record("at15=pass guest_shutdown=1 diagnostic_host_reap=2 independent_fat=exact")?;
    println!(
        "AT15 storage faults: dual diagnostics, write rejection and independent disk integrity verified"
    );
    Ok(())
}

fn commands(mode: &str, boot: &str) -> Vec<String> {
    let mut commands = [
        "system",
        "memory",
        "disks",
        "volumes",
        "ls",
        "write denied.txt x",
    ]
    .map(String::from)
    .to_vec();
    if mode == PRIMARY {
        commands.push("volumes | select read_only,gpt_primary_issue,gpt_backup_issue".into());
    } else {
        commands.extend([
            "operations".into(),
            format!("inspect operation {boot}:1"),
            "shutdown".into(),
        ]);
    }
    commands
}

impl Session {
    pub(super) fn storage_fault_poll(&mut self) -> Result<bool> {
        if self.power_done {
            return Ok(false);
        }
        let serial = read_serial(&self.serial)?;
        let ready = serial
            .lines()
            .find(|l| l.starts_with("RR:CONSOLE:READY "))
            .ok_or_else(|| bad("AT15 missing COM1 startup identity"))?;
        let facts = fields(ready)?;
        let boot = facts
            .get("boot_id")
            .ok_or_else(|| bad("AT15 missing boot ID"))?;
        let commands = commands(&self.mode, boot);
        for (i, command) in commands.iter().enumerate() {
            self.command(command, (i + 1) as u64)?;
            if i == 3 {
                self.snapshot("storage-volumes")?;
            } else if i == commands.len() - if self.mode == PRIMARY { 1 } else { 2 } {
                self.snapshot("storage-diagnosis")?;
            }
        }
        if self.mode == BOTH {
            self.snapshot_file_details("storage-file-details")?;
        }
        let input = commands
            .iter()
            .flat_map(|line| line.bytes().chain(*b"\r"))
            .collect();
        self.console_input_batched(input, 8)?;
        loop {
            let log = read_serial(&self.serial)?;
            if json_lines(&log, "RR:CONSOLE:REPLY ")?.len() == commands.len() {
                break;
            }
            if std::time::Instant::now() >= self.deadline {
                return Err(bad("AT15 COM1 replies incomplete"));
            }
            thread::sleep(Duration::from_millis(5));
        }
        self.power_done = true;
        if self.mode == PRIMARY {
            self.command("shutdown", commands.len() as u64 + 1)?;
            return Ok(false);
        }
        Ok(true)
    }
}

fn assert_table(reply: &Value, expected: Value) -> Result<()> {
    if reply["ok"] != true
        || !reply["operation_id"].is_null()
        || reply["output"]["kind"] != "table"
        || reply["output"]["truncated"] != false
        || reply["output"]["records"] != expected
    {
        return Err(bad(format!(
            "AT15 status table for command {}",
            reply["command_id"]
        )));
    }
    Ok(())
}

fn refused(reply: &Value, code: &str, path: &str) -> bool {
    reply["ok"] == false
        && reply["operation_id"].is_string()
        && reply["error"]["kind"] == "service"
        && reply["error"]["detail"]["code"] == code
        && reply["error"]["detail"]["stage"] == "Validate"
        && reply["error"]["detail"]["object"] == path
        && reply["error"]["detail"]["partial_effect"] == no_effect()
}

fn no_effect() -> Value {
    json!({"created":false,"written_bytes":0,"may_have_changed":false,"persistence_confirmed":false})
}

fn validate_replies(replies: &[Value], mode: &str, boot: &str) -> Result<()> {
    let first = format!("{boot}:1");
    assert_table(
        &replies[0],
        json!([["RadishRoot", env!("CARGO_PKG_VERSION"), boot, "kernel"]]),
    )?;
    let memory = &replies[1]["output"]["records"];
    assert_table(&replies[1], memory.clone())?;
    for (i, scope) in ["usable-frames", "heap"].into_iter().enumerate() {
        let row = &memory[i];
        let total = row[1].as_u64();
        let tracked = row[2].as_u64();
        let used = row[3].as_u64();
        if row[0] != scope
            || !matches!((total, tracked, used), (Some(t), Some(r), Some(u)) if t >= r && r >= u && u > 0)
        {
            return Err(bad("AT15 memory scope or counters"));
        }
    }
    let primary = mode == PRIMARY;
    if mode == BOTH {
        assert_table(&replies[2], json!([]))?;
        assert_table(&replies[3], json!([]))?;
    } else {
        assert_table(
            &replies[2],
            json!([[
                DISK,
                "managed-data-disk",
                1073741824_u64,
                primary,
                true,
                null
            ]]),
        )?;
        assert_table(
            &replies[3],
            json!([[
                VOLUME,
                DISK,
                938458624,
                primary,
                true,
                if primary { "ready" } else { "offline" },
                (!primary).then_some(&first),
                primary.then_some("header-crc"),
                null
            ]]),
        )?;
    }
    if primary {
        if replies[4]["ok"] != true
            || replies[4]["output"]
                != json!({
                    "kind":"files", "more":false, "entries":[{
                        "name":"seed.txt", "kind":"File", "size_bytes":SEED.len(),
                        "reference":{"boot_id":boot,"volume":VOLUME,"generation":0,"path":"/data/seed.txt"}
                    }]
                })
            || !refused(&replies[5], "ReadOnly", "/data/denied.txt")
        {
            return Err(bad("AT15 degraded GPT did not allow only reads"));
        }
        return assert_table(&replies[6], json!([[true, "header-crc", null]]));
    }

    let operations = &replies[6]["output"];
    let record = &replies[7]["output"]["record"];
    let cause = if mode == BOTH {
        "Gpt(Invalid { primary: HeaderCrc, backup: HeaderCrc })"
    } else {
        "Fat(Corrupt)"
    };
    if !refused(&replies[4], "Offline", "/data")
        || !refused(&replies[5], "Offline", "/data/denied.txt")
        || !refused(&replies[8], "Offline", "/data")
        || replies[6]["ok"] != true
        || !replies[6]["operation_id"].is_null()
        || operations["kind"] != "operations"
        || operations["evicted"] != 0
        || !operations["records"]
            .as_array()
            .is_some_and(|rs| rs.iter().any(|r| r == record))
        || replies[7]["ok"] != true
        || !replies[7]["operation_id"].is_null()
        || replies[7]["output"]["kind"] != "explanation"
        || record["operation_id"] != first
        || record["target"] != "/data"
        || record["request_kind"] != "List"
        || record["status"] != "Failed"
        || record["stage"] != "Mount"
        || record["error"]["code"] != "Corrupt"
        || record["error"]["cause"] != cause
        || record["partial_effect"] != no_effect()
    {
        return Err(bad(format!(
            "AT15 {mode} did not retain the original mount failure and offline guards"
        )));
    }
    Ok(())
}

pub(super) fn validate(
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    mode: &str,
) -> Result<()> {
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let commands = commands(mode, &boot);
    let primary = mode == PRIMARY;
    let gui = json_lines(output, "RR:T10:REPLY ")?;
    let uart = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let details = json_lines(output, "RR:T10:DETAIL ")?;
    let receipt_count: usize = commands.iter().map(|line| line.len() + 1).sum();
    if gui.len() != commands.len() + usize::from(primary)
        || uart.len() != commands.len()
        || !output
            .lines()
            .filter_map(|l| l.strip_prefix("RR:CONSOLE:INPUT seq="))
            .eq((1..=receipt_count).map(|i| i.to_string()))
        || output.contains("RR:CONSOLE:INPUT_ERROR ")
    {
        return Err(bad("AT15 command replies or COM1 receipts"));
    }
    for replies in [&gui, &uart] {
        if replies
            .iter()
            .enumerate()
            .any(|(i, r)| r["schema"] != "radishroot.command.v1" || r["command_id"] != i + 1)
        {
            return Err(bad("AT15 command identity"));
        }
        validate_replies(replies, mode, &boot)?;
    }
    for (i, snapshot) in snapshots.iter().enumerate() {
        let frame = fields(&snapshot.frame)?;
        if number(&frame, "list_ok")? != u64::from(primary)
            || number(&frame, "entries")? != u64::from(primary)
            || number(&frame, "pending")? != 0
            || number(&frame, "resets")? != 0
            || number(&frame, "details")? != u64::from(i == 3)
        {
            return Err(bad(format!("AT15 graphical state for {}", snapshot.name)));
        }
    }
    let detail = mode == BOTH;
    if snapshots.len() != 3 + usize::from(detail) || details.len() != usize::from(detail) {
        return Err(bad("AT15 graphical evidence count"));
    }
    if detail {
        if !output.contains("RR:T04:GPT_UNMOUNTABLE code=GPT_INVALID cause=Invalid { primary: HeaderCrc, backup: HeaderCrc }")
            || !output.contains("RR:T04:STOP reset=confirmed bus_master=0 allocations=0 shared=0")
            || output.contains("RR:T04:READ ")
            || output.contains("RR:T04:LIVE ")
            || !output.contains("RR:T08:AVAILABLE generation=0 state=Unavailable")
            || details[0]["output"]["record"] != uart[7]["output"]["record"]
        {
            return Err(bad("AT15 invalid GPT touched DATA or lost the file-pane diagnosis"));
        }
    } else {
        cases::live_device(output, primary)?;
    }
    if primary {
        if !output.contains("RR:T04:GPT_DIAGNOSTIC primary=Some(HeaderCrc) backup=None")
            || gui.last().unwrap()["output"]["kind"] != "power-prepared"
        {
            return Err(bad(
                "AT15 primary GPT degradation or normal shutdown missing",
            ));
        }
    } else if output.contains("RR:T12:REQUEST ") {
        return Err(bad("AT15 offline storage reached platform power"));
    }
    Ok(())
}
