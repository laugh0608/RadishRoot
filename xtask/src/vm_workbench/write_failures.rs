//! T21 独立故障盘验收，检查写入、写回、原操作和盘面证据。
use super::{Session, Snapshot, bad, cases, fields, json_lines, key_event, number};
use crate::{
    boot_image::{self, Manifest},
    build,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage,
};
use serde_json::json;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const CAPACITY: &str = "t21-near-full";
const COPY: &str = "t21-copy-details";
const FILE_SYNC: &str = "t21-file-details";
pub(crate) const WRITE_FLUSH: &str = "t21-write-flush";
const BEFORE: &str = "write-failure-result";
const DETAIL: &str = "write-failure-details";
const RECOVERY: &str = "write-failure-status";
const PAYLOAD: &[u8] = b"payload";
const REVISED: &[u8] = b"revised";
const PREVIOUS: &[u8] = b"previous GUI target\n";
const SECTOR: u64 = 512;

struct Case {
    name: &'static str,
    fault: &'static str,
    command: &'static str,
    target: &'static str,
    stage: &'static str,
    last: &'static str,
    code: &'static str,
    cause: &'static str,
    bytes: usize,
    created: bool,
    target_state: &'static str,
    observe: &'static str,
}

const CASES: [Case; 4] = [
    Case {
        name: CAPACITY,
        fault: "",
        command: "cp input.bin failed.txt",
        target: "/data/failed.txt",
        stage: "Copy",
        last: "Create",
        code: "ResourceLimit",
        cause: "Budget",
        bytes: 512,
        created: true,
        target_state: "unknown",
        observe: "observe-file",
    },
    Case {
        name: COPY,
        fault: super::transfers::FAILURE,
        command: "cp --overwrite input.bin replace.bin",
        target: "/data/replace.bin",
        stage: "Copy",
        last: "Truncate",
        code: "Io",
        cause: "InjectedWrite",
        bytes: 4096,
        created: false,
        target_state: "unknown",
        observe: "observe-copy",
    },
    Case {
        name: FILE_SYNC,
        fault: "t10-file-sync",
        command: "write failed.txt payload",
        target: "/data/failed.txt",
        stage: "FileSync",
        last: "Write",
        code: "Io",
        cause: "InjectedWrite",
        bytes: PAYLOAD.len(),
        created: true,
        target_state: "unknown",
        observe: "observe-file",
    },
    Case {
        name: WRITE_FLUSH,
        fault: WRITE_FLUSH,
        command: "write --overwrite replace.bin revised",
        target: "/data/replace.bin",
        stage: "DeviceFlush",
        last: "Unmount",
        code: "Io",
        cause: "InjectedFlush",
        bytes: REVISED.len(),
        created: false,
        target_state: "present",
        observe: "verify",
    },
];

pub(super) fn is_case(mode: &str) -> bool {
    CASES.iter().any(|case| case.name == mode)
}

fn case(mode: &str) -> Result<&'static Case> {
    CASES
        .iter()
        .find(|case| case.name == mode)
        .ok_or_else(|| bad("unknown T21 write failure case"))
}

fn input(size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| ((i * 17 + 91 + i / 256) % 256) as u8)
        .collect()
}

fn fixture(mode: &str, observing: bool) -> Vec<Expected> {
    let mut files = vec![Expected {
        id: "untouched",
        path: "untouched.txt".into(),
        bytes: b"T21 unrelated file\n".to_vec(),
    }];
    if matches!(mode, CAPACITY | COPY) {
        files.push(Expected {
            id: "input",
            path: "input.bin".into(),
            bytes: input(if mode == CAPACITY { 1024 } else { 9001 }),
        });
    }
    if (mode == COPY && !observing) || mode == WRITE_FLUSH {
        let bytes = if observing { REVISED } else { PREVIOUS };
        files.push(Expected {
            id: "replace",
            path: "replace.bin".into(),
            bytes: bytes.to_vec(),
        });
    }
    files
}

// 独立读取小型测试卷的两份 FAT。只接受 prepare-near-full 创建的固定形状。
fn free_clusters(disk: &Path, manifest: &Manifest) -> Result<(usize, Option<u64>)> {
    let start = manifest.number("data_start")? * SECTOR;
    let mut file = fs::File::open(disk)?;
    file.seek(SeekFrom::Start(start))?;
    let mut bpb = [0; SECTOR as usize];
    file.read_exact(&mut bpb)?;
    let word = |at| u16::from_le_bytes([bpb[at], bpb[at + 1]]) as u64;
    let dword = |at| u32::from_le_bytes(bpb[at..at + 4].try_into().unwrap()) as u64;
    let (reserved, total, fat_sectors) = (word(14), dword(32), dword(36));
    let data_start = reserved + 2 * fat_sectors;
    if word(11) != SECTOR
        || bpb[13..17] != [1, 32, 0, 2]
        || total != 73728
        || fat_sectors > 1024
        || data_start >= total
        || (total - data_start + 2) * 4 > fat_sectors * SECTOR
    {
        return Err(bad("T21 near-full FAT32 geometry"));
    }
    file.seek(SeekFrom::Start(start + reserved * SECTOR))?;
    let mut fat = vec![0; (fat_sectors * SECTOR) as usize];
    let mut mirror = vec![0; fat.len()];
    file.read_exact(&mut fat)?;
    file.read_exact(&mut mirror)?;
    if fat != mirror {
        return Err(bad("T21 near-full FAT copies differ"));
    }
    let mut count = 0;
    let mut last = None;
    for cluster in 2..(total - data_start + 2) {
        let at = cluster as usize * 4;
        let entry = u32::from_le_bytes(fat[at..at + 4].try_into().unwrap());
        if entry & 0x0fff_ffff == 0 {
            count += 1;
            last = Some(start + (data_start + cluster - 2) * SECTOR);
        }
    }
    Ok((count, last))
}

pub(crate) fn execute(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let injected_kernel = build::kernel(context, runner, true, true, true)?;
    for case in &CASES {
        let boot = if case.fault.is_empty() {
            source.to_path_buf()
        } else {
            boot_image::create(
                &context.root,
                runner,
                manifest,
                &injected_kernel,
                case.fault,
            )?
        };
        exercise(
            context,
            runner,
            manifest,
            machine,
            source,
            Some(&boot),
            case,
        )?;
    }
    runner.record("t21_write_failures=pass first_errors_preserved=true power_blocked=true independent_fat=checked")?;
    println!(
        "T21 write failures: capacity, interrupted overwrite, file sync and final flush verified"
    );
    Ok(())
}

pub(crate) fn installed_capacity(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    exercise(
        context,
        runner,
        manifest,
        machine,
        source,
        None,
        case(CAPACITY)?,
    )
}

fn exercise(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
    boot: Option<&Path>,
    case: &Case,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, runner)?;
    let check = |runner: &mut Runner, mode, observing| {
        vm_fat::tools_with_files(
            context,
            runner,
            manifest,
            &data,
            FatCheck {
                mode,
                files: fixture(case.name, observing),
                directories: vec![],
            },
        )
    };
    let remaining = if case.name == CAPACITY {
        check(runner, "prepare-near-full", false)?;
        let (1, Some(offset)) = free_clusters(&data, manifest)? else {
            return Err(bad("T21 fixture must have one free cluster"));
        };
        Some(offset)
    } else {
        check(runner, "prepare", false)?;
        check(runner, "verify", false)?;
        None
    };
    vm_fat::outside_unchanged(source, &data, manifest)?;
    let before = vm_fat::sha(&data, runner)?;
    vm::boot_workbench_scenario(
        runner,
        manifest,
        machine,
        BootSpec {
            boot_disk: boot.unwrap_or(&data),
            data_disk: boot.map(|_| data.as_path()),
            readonly: false,
            mode: case.fault,
        },
        case.name,
    )?;
    let after = vm_fat::sha(&data, runner)?;
    if after == before {
        return Err(bad("T21 no observed DATA write"));
    }
    vm_fat::outside_unchanged(source, &data, manifest)?;
    let observation = check(runner, case.observe, true)?;
    let fsck_exit = fs::read_to_string(observation.join("fsck-exit.txt"))?;
    match case.name {
        CAPACITY => {
            if free_clusters(&data, manifest)? != (0, None) {
                return Err(bad("T21 did not exhaust the last free cluster"));
            }
            let mut file = fs::File::open(&data)?;
            let offset = remaining.expect("near-full fixture cluster offset");
            file.seek(SeekFrom::Start(offset))?;
            let mut payload = [0; SECTOR as usize];
            file.read_exact(&mut payload)?;
            if payload.as_slice() != input(512) || fsck_exit.trim() != "1" {
                return Err(bad("T21 independent last-cluster bytes or FAT observation"));
            }
            runner.record(&format!("t21_capacity_fixture=exhausted free_clusters=1_to_0 confirmed_payload_offset={offset} confirmed_payload_bytes=512"))?;
        }
        COPY => {
            let read_exit = fs::read_to_string(observation.join("observe-copy-exit.txt"))?;
            if read_exit.trim() != "0"
                || fsck_exit.trim() != "1"
                || fs::read(observation.join("observed-copy.bin"))? != input(PREVIOUS.len())
            {
                return Err(bad("T21 overwrite fault independent FAT observation"));
            }
            runner.record(&format!(
                "t21_copy_fixture=old_directory_length_with_replaced_prefix observed_bytes={}",
                PREVIOUS.len()
            ))?;
        }
        FILE_SYNC if fsck_exit.trim() != "1" => {
            return Err(bad("T21 file sync fault FAT observation"));
        }
        _ => (),
    }
    runner.record(&format!("t21_case={} data_sha256_before={before} data_sha256_after={after} fsck_exit={} host_reaped=true", case.name, fsck_exit.trim()))?;
    Ok(())
}

impl Session {
    pub(super) fn write_failure_poll(&mut self) -> Result<bool> {
        let case = case(&self.mode)?;
        if case.name == CAPACITY {
            self.type_text(case.command)?;
            let releases = number(&fields(&self.state()?)?, "releases")?;
            self.send(json!([key_event("ret", true), key_event("ret", false)]))?;
            self.wait_until(self.deadline, |line| {
                let f = fields(line)?;
                Ok(number(&f, "releases")? == releases + 1
                    && number(&f, "results")? == 1
                    && number(&f, "pending")? == 0)
            })?;
        } else {
            self.command(case.command, 1)?;
        }
        self.snapshot(BEFORE)?;
        let output = crate::vm_graphics::read_serial(&self.serial)?;
        let reply = json_lines(&output, "RR:T10:REPLY ")?;
        let id = reply
            .first()
            .and_then(|reply| reply["operation_id"].as_str())
            .ok_or_else(|| bad("T21 missing failed operation ID"))?;
        self.click(590, 116)?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot(DETAIL)?;
        self.tap("esc")?;
        self.wait_for_focus("Input")?;
        self.command("shutdown", 2)?;
        self.command("reboot", 3)?;
        self.command("volumes | select mount_state,failure_operation", 4)?;
        self.snapshot(RECOVERY)?;
        self.console_input(format!("inspect operation {id}\r").into_bytes())?;
        Ok(true)
    }
}

pub(super) fn validate(
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    mode: &str,
) -> Result<()> {
    let case = case(mode)?;
    cases::live_device(output, false)?;
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let replies = json_lines(output, "RR:T10:REPLY ")?;
    let details = json_lines(output, "RR:T10:DETAIL ")?;
    let serial = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let ([failed, shutdown, reboot, volumes], [detail], [serial]) =
        (replies.as_slice(), details.as_slice(), serial.as_slice())
    else {
        return Err(bad("T21 reply count"));
    };
    let id = format!("{boot}:3");
    let received = output
        .lines()
        .filter(|line| line.starts_with("RR:CONSOLE:INPUT "));
    let expected_bytes = "inspect operation \r".len() + id.len();
    if received
        .map(|line| fields(line).and_then(|f| number(&f, "seq")))
        .collect::<Result<Vec<_>>>()?
        != (1..=expected_bytes as u64).collect::<Vec<_>>()
    {
        return Err(bad("T21 COM1 receipt sequence"));
    }
    let error = &failed["error"]["detail"];
    let effect = &error["partial_effect"];
    let record = &detail["output"]["record"];
    if failed["ok"] != false
        || failed["operation_id"] != id
        || failed.get("output").is_some()
        || error["code"] != case.code
        || error["stage"] != case.stage
        || error["last_completed"] != case.last
        || error["object"] != case.target
        || !error["cause"]
            .as_str()
            .is_some_and(|cause| cause.contains(case.cause))
        || effect["created"] != case.created
        || effect["written_bytes"] != case.bytes
        || effect["target_truncated"].as_bool().unwrap_or(false) == case.created
        || effect["may_have_changed"] != true
        || effect["target_state"] != case.target_state
        || effect["persistence"] != "unknown"
        || effect["persistence_confirmed"] != false
        || record["operation_id"] != id
        || record["status"] != "Failed"
        || record["stage"] != case.stage
        || record["last_completed"] != case.last
        || record["target"] != case.target
        || record["partial_effect"] != *effect
        || record["error"] != *error
        || serial["output"]["record"] != *record
        || serial["ok"] != true
        || detail["ok"] != true
    {
        return Err(bad(format!(
            "T21 failed write facts differ in {}",
            case.name
        )));
    }
    for reply in [shutdown, reboot] {
        if reply["ok"] != false
            || reply["error"]["detail"]["stage"] != "Validate"
            || reply["error"]["detail"]["code"] != "Offline"
        {
            return Err(bad("T21 normal power was not rejected"));
        }
    }
    if output.contains("RR:T12:REQUEST ")
        || output.contains("RR:T12:STOP ")
        || volumes["ok"] != true
        || volumes["output"]["records"] != json!([["offline", id]])
    {
        return Err(bad("T21 power gate or original offline operation"));
    }
    let update = output
        .lines()
        .filter(|line| line.starts_with("RR:T11:PAGE "))
        .map(fields)
        .collect::<Result<Vec<_>>>()?;
    if !update.iter().any(|f| {
        f.get("source") == Some(&"3")
            && f.get("generation") == Some(&"1")
            && f.get("update") == Some(&"failed")
            && f.get("ok") == Some(&"0")
    }) {
        return Err(bad(
            "T21 workbench did not invalidate the affected directory",
        ));
    }
    if snapshots.len() != 4 {
        return Err(bad("T21 screen count"));
    }
    for (snapshot, name, results, focused) in snapshots
        .iter()
        .zip([
            ("workbench-initial", 0, "Input"),
            (BEFORE, 1, "Input"),
            (DETAIL, 1, "CloseDetails"),
            (RECOVERY, 4, "Input"),
        ])
        .map(|(snapshot, (name, results, focus))| (snapshot, name, results, focus))
    {
        let frame = fields(&snapshot.frame)?;
        if snapshot.name != name
            || number(&frame, "results")? != results
            || frame.get("focus") != Some(&focused)
        {
            return Err(bad(format!("T21 screen checkpoint {name}")));
        }
    }
    Ok(())
}
