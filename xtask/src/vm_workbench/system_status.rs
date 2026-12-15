//! AT24 在普通内核上核对驱动与分配器状态，并打开原操作详情。
use super::{Session, Snapshot, bad, cases, fields, json_lines, number, power};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_graphics, vm_storage,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(super) const READ_ONLY: &str = "t20-readonly";
const OFFLINE: &str = "t20-offline";
// 固定制盘配方的 GPT GUID，按磁盘原始字节序写出。
const DISK: &str = "11111111222233438444555555555555";
const VOLUME: &str = "78563412341234428234123456789abc";
const COUNTS: usize = 8;

pub(super) fn is_case(mode: &str) -> bool {
    matches!(mode, READ_ONLY | OFFLINE)
}

pub(super) fn replayable(mode: &str, frame: &str) -> bool {
    mode == READ_ONLY
        && matches!(
            frame,
            "workbench-initial" | "status-disks" | "status-volumes" | "status-detail"
        )
}

pub(crate) fn execute(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let clean = vm_storage::clone_sparse(source, runner)?;
    let check = |runner: &mut Runner, mode| {
        vm_fat::tools_with_files(
            context,
            runner,
            manifest,
            &clean,
            FatCheck {
                mode,
                files: vec![Expected {
                    id: "seed",
                    path: "seed.txt".into(),
                    bytes: b"T20 state fixture\n".to_vec(),
                }],
                directories: vec![],
            },
        )
    };
    check(runner, "prepare")?;
    let fault = vm_storage::clone_sparse(&clean, runner)?;
    vm_fat::corrupt_sector_size(&fault, manifest)?;
    for (mode, data, readonly) in [(READ_ONLY, &clean, true), (OFFLINE, &fault, false)] {
        let before = vm_fat::sha(data, runner)?;
        vm::boot_workbench(runner, manifest, machine, source, data, readonly, mode)?;
        let after = vm_fat::sha(data, runner)?;
        if before != after {
            return Err(bad(format!("AT24 {mode} DATA changed")));
        }
        vm_fat::outside_unchanged(source, data, manifest)?;
        runner.record(&format!(
            "at24_case={mode} data_sha256_before={before} data_sha256_after={after}"
        ))?;
    }
    check(runner, "verify")?;
    runner.record(
        "at24_status=pass normal_guest_shutdown=1 offline_host_reap=1 clean_independent_fat=exact",
    )?;
    println!(
        "AT24 status: COM1, workbench, real devices, operation details and disk integrity verified"
    );
    Ok(())
}

fn commands() -> [String; COUNTS] {
    [
        "system".into(),
        "memory".into(),
        "disks".into(),
        "volumes".into(),
        "inspect system".into(),
        "inspect memory heap".into(),
        format!("inspect disk {DISK}"),
        format!("inspect volume {VOLUME}"),
    ]
}

fn operation(boot: &str, sequence: u64) -> String {
    format!("inspect operation {boot}:{sequence}")
}

fn serial_commands(boot: &str, offline: bool) -> Vec<String> {
    let mut commands = commands().to_vec();
    if offline {
        commands.push(operation(boot, 1));
    } else {
        commands.extend([operation(boot, 3), operation(boot, 4)]);
    }
    commands
}

fn input_bytes(commands: &[String]) -> Vec<u8> {
    commands
        .iter()
        .flat_map(|line| line.bytes().chain(*b"\r"))
        .collect()
}

impl Session {
    pub(super) fn system_status_poll(&mut self, state: &str) -> Result<bool> {
        if fields(state)?.get("power") == Some(&"failed") {
            return Err(bad("AT24 normal shutdown blocked"));
        }
        if self.power_done {
            return Ok(false);
        }
        let offline = self.mode == OFFLINE;
        let serial = vm_graphics::read_serial(&self.serial)?;
        let boot = fact(&serial, "RR:CONSOLE:READY ")?["boot_id"];
        for (i, command) in commands().iter().enumerate() {
            self.command(command, (i + 1) as u64)?;
            if let Some(name) = match i {
                1 => Some("status-memory"),
                2 => Some("status-disks"),
                3 => Some("status-volumes"),
                _ => None,
            } {
                self.snapshot(name)?;
            }
        }
        if offline {
            // 卷对象直接指向导致离线的第一笔挂载操作，而非此后的拒绝记录。
            self.status_detail()?;
            self.command("ls", 9)?;
            self.command(&operation(boot, 1), 10)?;
        } else {
            self.command("ls", 9)?;
            self.command("write denied.txt x", 10)?;
            self.command(&operation(boot, 3), 11)?;
            self.command(&operation(boot, 4), 12)?;
            self.status_detail()?;
        }
        self.console_input(input_bytes(&serial_commands(boot, offline)))?;
        self.power_done = true;
        if offline {
            self.command("pwd", 11)?;
            Ok(true) // 此卷已经离线，宿主在诊断完成后回收 QEMU。
        } else {
            self.command("shutdown", 13)?;
            Ok(false)
        }
    }

    fn status_detail(&mut self) -> Result<()> {
        self.click(590, 116)?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot("status-detail")?;
        self.tap("esc")?;
        self.wait_for_focus("Input")
    }
}

fn fact<'a>(log: &'a str, prefix: &str) -> Result<BTreeMap<&'a str, &'a str>> {
    let mut matching = log.lines().filter(|line| line.starts_with(prefix));
    let line = matching
        .next()
        .ok_or_else(|| bad(format!("AT24 missing {prefix}")))?;
    if matching.next().is_some() {
        return Err(bad(format!("AT24 duplicate {prefix}")));
    }
    fields(line)
}

fn rows(reply: &Value) -> Result<&[Value]> {
    if reply["ok"] != true
        || reply["output"]["kind"] != "table"
        || reply["output"]["truncated"] != false
        || !reply["operation_id"].is_null()
    {
        return Err(bad(
            "AT24 missing status table or unexpected service operation",
        ));
    }
    reply["output"]["records"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| bad("AT24 missing records"))
}

struct Facts<'a> {
    boot: &'a str,
    readonly: bool,
    frame_total: u64,
    frame_tracked: u64,
    frame_allocated: u64,
    heap_total: u64,
    heap_peak: u64,
}

fn verify_tables(replies: &[Value], facts: &Facts<'_>) -> Result<()> {
    let [
        system,
        memory,
        disks,
        volumes,
        inspect_system,
        inspect_heap,
        inspect_disk,
        inspect_volume,
    ] = &replies[..COUNTS]
    else {
        unreachable!("AT24 reply count already checked");
    };
    let system_expected = json!([
        "RadishRoot",
        env!("CARGO_PKG_VERSION"),
        facts.boot,
        "kernel"
    ]);
    for reply in [system, inspect_system] {
        if rows(reply)? != [system_expected.clone()] {
            return Err(bad("AT24 system identity"));
        }
    }
    let [frames, heap] = rows(memory)? else {
        return Err(bad("AT24 memory scope count"));
    };
    if *frames
        != json!([
            "usable-frames",
            facts.frame_total,
            facts.frame_tracked,
            facts.frame_allocated
        ])
    {
        return Err(bad("AT24 frame accounting differs from runtime counters"));
    }
    let [heap_object] = rows(inspect_heap)? else {
        return Err(bad("AT24 inspected heap scope count"));
    };
    for row in [heap, heap_object] {
        let allocated = row[3]
            .as_u64()
            .filter(|used| (1..=facts.heap_peak).contains(used));
        if allocated.is_none()
            || *row != json!(["heap", facts.heap_total, facts.heap_total, allocated])
        {
            return Err(bad("AT24 heap accounting differs from allocator scope"));
        }
    }
    let disk_expected = json!([
        DISK,
        "managed-data-disk",
        1073741824,
        facts.readonly,
        true,
        null
    ]);
    let failure = (!facts.readonly).then(|| format!("{}:1", facts.boot));
    let volume_expected = json!([
        VOLUME,
        DISK,
        938458624,
        facts.readonly,
        true,
        if facts.readonly { "ready" } else { "offline" },
        failure,
        null,
        null
    ]);
    for reply in [disks, inspect_disk] {
        if rows(reply)? != [disk_expected.clone()] {
            return Err(bad("AT24 GPT disk or block driver facts"));
        }
    }
    for reply in [volumes, inspect_volume] {
        if rows(reply)? != [volume_expected.clone()] {
            return Err(bad("AT24 partition or live mount state"));
        }
    }
    Ok(())
}

fn verify_operation(
    reply: &Value,
    id: &str,
    request: &str,
    stage: &str,
    error: Option<&str>,
) -> Result<Value> {
    let record = &reply["output"]["record"];
    if reply["ok"] != true
        || reply["output"]["kind"] != "explanation"
        || !reply["operation_id"].is_null()
        || record["operation_id"] != id
        || record["request_kind"] != request
        || record["stage"] != stage
        || record["target"]
            != if request == "CreateText" {
                "/data/denied.txt"
            } else {
                "/data"
            }
        || record["status"]
            != if error.is_some() {
                "Failed"
            } else {
                "Succeeded"
            }
        || record["error"]["code"].as_str() != error
        || record["partial_effect"]
            != json!({"created":false,"written_bytes":0,"may_have_changed":false,"persistence_confirmed":false})
    {
        return Err(bad(format!("AT24 incorrect operation detail for {id}")));
    }
    Ok(record.clone())
}

pub(super) fn validate(
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    mode: &str,
) -> Result<()> {
    let readonly = mode == READ_ONLY;
    cases::live_device(output, readonly)?;
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let frame_stats = fact(output, "RR:T06:MEMORY scope=usable-frames ")?;
    let heap_stats = fact(output, "RR:T06:MEMORY scope=heap ")?;
    let [initial, memory, disks, volumes, details] = snapshots else {
        return Err(bad("AT24 screen count"));
    };
    for (snapshot, name, results, focus) in [
        (initial, "workbench-initial", 0, "Input"),
        (memory, "status-memory", 2, "Input"),
        (disks, "status-disks", 3, "Input"),
        (volumes, "status-volumes", 4, "Input"),
        (
            details,
            "status-detail",
            if readonly { 12 } else { 8 },
            "CloseDetails",
        ),
    ] {
        let frame = fields(&snapshot.frame)?;
        if snapshot.name != name
            || frame.get("focus") != Some(&focus)
            || number(&frame, "results")? != results
            || number(&frame, "list_ok")? != u64::from(readonly)
            || number(&frame, "resets")? != 0
        {
            return Err(bad(format!("AT24 screen state {name}")));
        }
    }
    let heap_peak = output
        .lines()
        .filter(|line| line.starts_with("RR:T10:FRAME "))
        .map(|frame| number(&fields(frame)?, "heap_peak"))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .max()
        .unwrap_or(0);
    let facts = Facts {
        boot: &boot,
        readonly,
        frame_total: number(&frame_stats, "total_bytes")?,
        frame_tracked: number(&frame_stats, "tracked_bytes")?,
        frame_allocated: number(&fields(&memory.frame)?, "frame_bytes")?,
        heap_total: number(&heap_stats, "total_bytes")?,
        heap_peak,
    };
    if facts.heap_total != 1048576
        || facts.heap_peak > facts.heap_total
        || facts.frame_allocated > facts.frame_tracked
        || facts.frame_tracked > facts.frame_total
    {
        return Err(bad("AT24 invalid allocator accounting bounds"));
    }
    let gui = json_lines(output, "RR:T10:REPLY ")?;
    let uart = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let detail = json_lines(output, "RR:T10:DETAIL ")?;
    let [detail] = detail.as_slice() else {
        return Err(bad("AT24 expected one workbench detail"));
    };
    let uart_input = input_bytes(&serial_commands(&boot, !readonly));
    let receipts = output
        .lines()
        .filter_map(|line| line.strip_prefix("RR:CONSOLE:INPUT seq="));
    if gui.len() != if readonly { 13 } else { 11 }
        || uart.len() != if readonly { 10 } else { 9 }
        || !receipts.eq((1..=uart_input.len()).map(|i| i.to_string()))
        || output.contains("RR:CONSOLE:INPUT_ERROR ")
    {
        return Err(bad("AT24 command replies or input receipts"));
    }
    let detail_command = if readonly { 13 } else { 9 };
    if detail["command_id"] != detail_command || detail["schema"] != "radishroot.command.v1" {
        return Err(bad("AT24 workbench detail command identity"));
    }
    for (replies, detail_command) in [(&gui, Some(detail_command)), (&uart, None)] {
        if replies.iter().enumerate().any(|(i, reply)| {
            let position = i + 1;
            // Details 是工作台提交的另一个 Shell 命令，序号在独立的 DETAIL 帧中。
            let id = position + usize::from(detail_command.is_some_and(|id| position >= id));
            reply["command_id"] != id || reply["schema"] != "radishroot.command.v1"
        }) {
            return Err(bad("AT24 command identity or reply schema"));
        }
        verify_tables(replies, &facts)?;
    }
    if readonly {
        if gui[8]["ok"] != true
            || gui[8]["output"]["kind"] != "files"
            || gui[8]["operation_id"] != format!("{boot}:3")
            || gui[9]["ok"] != false
            || gui[9]["operation_id"] != format!("{boot}:4")
            || gui[9]["error"]["detail"]["code"] != "ReadOnly"
        {
            return Err(bad(
                "AT24 expected successful list and read-only write rejection",
            ));
        }
        let success = verify_operation(&gui[10], &format!("{boot}:3"), "List", "Complete", None)?;
        let failure = verify_operation(
            &gui[11],
            &format!("{boot}:4"),
            "CreateText",
            "Validate",
            Some("ReadOnly"),
        )?;
        if uart[8]["output"]["record"] != success
            || uart[9]["output"]["record"] != failure
            || detail["output"]["record"] != failure
        {
            return Err(bad("AT24 readonly details differ across inputs"));
        }
        power::validate_request(output, &gui[12], "Shutdown")?;
    } else {
        let first = verify_operation(
            &gui[9],
            &format!("{boot}:1"),
            "List",
            "Mount",
            Some("Corrupt"),
        )?;
        if uart[8]["output"]["record"] != first
            || detail["output"]["record"] != first
            || !output.contains("RR:T08:DEFAULT_ERROR code=Corrupt stage=Mount")
            || gui[8]["error"]["detail"]["code"] != "Offline"
            || gui[8]["operation_id"] != format!("{boot}:3")
            || gui[10]["output"] != json!({"kind":"directory","path":"/data"})
            || output.contains("RR:T12:REQUEST ")
        {
            return Err(bad("AT24 offline original cause or input recovery"));
        }
    }
    Ok(())
}
