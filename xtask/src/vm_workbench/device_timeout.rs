//! T23 请求已发布时的 DMA 隔离、复位和只读诊断。
use super::{Session, Snapshot, bad, cases, fields, json_lines, key_event, number};
use crate::{
    boot_image::{self, Manifest},
    build,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_graphics::read_serial,
    vm_storage,
};
use serde_json::json;
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

pub(crate) const TIMEOUT: &str = "t23-block-timeout";
pub(crate) const UNCONFIRMED: &str = "t23-reset-unconfirmed";
const REQUEST_NS: u64 = 2_000_000_000;
const RESET_NS: u64 = 100_000_000;

pub(crate) fn is_case(mode: &str) -> bool {
    matches!(mode, TIMEOUT | UNCONFIRMED)
}

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, r)?;
    let check = |r: &mut Runner, mode| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: vec![Expected {
                    id: "seed",
                    path: "seed.txt".into(),
                    bytes: b"T23 timeout fixture\n".to_vec(),
                }],
                directories: vec![],
            },
        )
    };
    check(r, "prepare")?;
    let before = vm_fat::sha(&data, r)?;
    let kernel = build::kernel(c, r, true, true, true)?;
    for mode in [TIMEOUT, UNCONFIRMED] {
        let boot = boot_image::create(&c.root, r, m, &kernel, mode)?;
        vm::boot_workbench_scenario(
            r,
            m,
            machine,
            BootSpec {
                boot_disk: &boot,
                data_disk: Some(&data),
                readonly: true,
                mode,
            },
            mode,
        )?;
        if vm_fat::sha(&data, r)? != before {
            return Err(bad("T23 read-only device timeout disk changed"));
        }
        r.record(&format!(
            "t23_device_case={mode} sha256={before} host_reaped=true"
        ))?;
    }
    check(r, "verify")?;
    vm_fat::outside_unchanged(source, &data, m)?;
    r.record("t23_device_timeout=pass bounded_request=true dma_release_after_confirmed_reset=true unconfirmed_resources_retained=true independent_fat=exact")?;
    println!(
        "T23 device timeout: recovery to diagnostics and unconfirmed-reset quarantine verified"
    );
    Ok(())
}

impl Session {
    fn wait_for_timeout_line(&self, marker: &str) -> Result<String> {
        let deadline = self.deadline.min(Instant::now() + Duration::from_secs(5));
        loop {
            let output = read_serial(&self.serial)?;
            if output.lines().any(|line| line.starts_with(marker)) {
                return Ok(output);
            }
            if output.contains(":FAIL ") || Instant::now() >= deadline {
                return Err(bad(format!("T23 missing {marker}")));
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub(super) fn device_timeout_poll(&mut self) -> Result<bool> {
        self.type_text("sync")?;
        self.send(json!([key_event("ret", true), key_event("ret", false)]))?;
        self.wait_for_timeout_line("RR:T23:INJECTION ")?;
        self.snapshot("t23-request-pending")?;
        if self.mode == UNCONFIRMED {
            self.wait_for_timeout_line("RR:T23:HALTED ")?;
            return Ok(true);
        }

        // 等待中送入一个键，按真实 PS/2 回执继续输入，避免把 FIFO 当成粘贴入口。
        self.send(json!([key_event("s", true), key_event("s", false)]))?;
        if read_serial(&self.serial)?.contains("RR:T23:WAIT ") {
            return Err(bad("T23 status input was sent after the request wait"));
        }
        self.wait_until(self.deadline, |line| {
            let frame = fields(line)?;
            Ok(number(&frame, "results")? == 1
                && number(&frame, "pending")? == 0
                && number(&frame, "input_bytes")? == 1)
        })?;
        self.command("ystem", 2)?;
        self.snapshot("t23-queued-system-query")?;
        self.click(440, 116)?;
        self.click(590, 116)?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot("t23-original-timeout")?;
        self.tap("ret")?;
        self.wait_for_focus("Input")?;
        self.command("volumes | select mount_state,failure_operation", 3)?;
        self.command("ls", 4)?;
        self.command("shutdown", 5)?;
        self.command("reboot", 6)?;
        self.snapshot("t23-offline-usable")?;
        let current = read_serial(&self.serial)?;
        let replies = json_lines(&current, "RR:T10:REPLY ")?;
        let id = replies
            .first()
            .and_then(|r| r["operation_id"].as_str())
            .ok_or_else(|| bad("T23 missing original operation"))?;
        self.console_input(format!("inspect operation {id}\r").into_bytes())?;
        Ok(true)
    }
}

fn fact<'a>(output: &'a str, marker: &str) -> Result<&'a str> {
    let mut matching = output.lines().filter(|line| line.starts_with(marker));
    let found = matching
        .next()
        .ok_or_else(|| bad(format!("T23 missing {marker}")))?;
    if matching.next().is_some() {
        return Err(bad(format!("T23 duplicate {marker}")));
    }
    Ok(found)
}

fn wait_bound(wait: &str, stage: &str, minimum: u64) -> Result<()> {
    let f = fields(wait)?;
    let elapsed = number(&f, "elapsed_ns")?;
    let reason = f.get("reason").copied();
    if f.get("stage").copied() != Some(stage)
        || elapsed > minimum + 50_000_000
        || !(reason == Some("DEADLINE") && elapsed >= minimum
            || stage == "reset" && reason == Some("POLL_BUDGET_EXHAUSTED") && elapsed < minimum)
    {
        return Err(bad(format!("T23 {stage} wait bound {wait}")));
    }
    Ok(())
}

pub(super) fn validate(
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    mode: &str,
) -> Result<()> {
    cases::live_device(output, true)?;
    let injected = fact(output, "RR:T23:INJECTION ")?;
    if injected
        != format!(
            "RR:T23:INJECTION stage=Flush submitted=real hide_used=1 hide_reset={}",
            u8::from(mode == UNCONFIRMED)
        )
    {
        return Err(bad("T23 injected request identity"));
    }
    let mut waits = output
        .lines()
        .filter(|line| line.starts_with("RR:T23:WAIT "));
    let request = waits.next().ok_or_else(|| bad("T23 request wait absent"))?;
    wait_bound(request, "request", REQUEST_NS)?;
    let quarantine = fact(output, "RR:T23:QUARANTINE ")?;
    if quarantine
        != "RR:T23:QUARANTINE first=BLOCK_TIMEOUT stage=Flush shares=2 allocations=2 release_rejected=1 allocation_rejected=1"
        || !(output.find(injected) < output.find(request)
            && output.find(request) < output.find(quarantine))
    {
        return Err(bad("T23 premature DMA release or quarantine evidence"));
    }
    let replies = json_lines(output, "RR:T10:REPLY ")?;
    if mode == UNCONFIRMED {
        let reset = waits.next().ok_or_else(|| bad("T23 reset wait absent"))?;
        wait_bound(reset, "reset", RESET_NS)?;
        let halted = fact(output, "RR:T23:HALTED ")?;
        let state = fields(halted)?;
        let reason = match fields(reset)?.get("reason") {
            Some(&"DEADLINE") => "BLOCK_TIMEOUT",
            _ => "BLOCK_POLL_BUDGET",
        };
        if waits.next().is_some()
            || !replies.is_empty()
            || snapshots.len() != 2
            || output.contains("RR:T23:OFFLINE ")
            || state.get("first") != Some(&"BLOCK_TIMEOUT")
            || state.get("reason") != Some(&reason)
            || state.get("stage") != Some(&"reset")
            || number(&state, "shares_retained")? != 2
            || number(&state, "allocations_retained")? != 2
            || output.find(quarantine) >= output.find(reset)
            || output.find(reset) >= output.find(halted)
        {
            return Err(bad("T23 unconfirmed reset abandoned DMA or continued"));
        }
        return Ok(());
    }
    let offline = fact(output, "RR:T23:OFFLINE ")?;
    if offline
        != "RR:T23:OFFLINE first=BLOCK_TIMEOUT reset=confirmed bus_master=0 allocations=0 shares=0 copy_back=0"
        || output.find(quarantine) >= output.find(offline)
        || waits.next().is_some()
        || output.contains("RR:T23:HALTED ")
        || output.contains("RR:T12:REQUEST ")
        || snapshots.len() != 5
    {
        return Err(bad("T23 confirmed reset or query checkpoints"));
    }
    let [failed, system, volume, list, shutdown, reboot] = replies.as_slice() else {
        return Err(bad("T23 workbench reply count"));
    };
    let id = format!("{:032x}:3", u128::from_be_bytes(boot));
    let error = &failed["error"]["detail"];
    if failed["operation_id"] != id
        || failed["ok"] != false
        || error["stage"] != "DeviceFlush"
        || error["code"] != "Io"
        || error["last_completed"] != "Unmount"
        || !error["cause"]
            .as_str()
            .is_some_and(|cause| cause.contains("kind: Timeout"))
        || error["partial_effect"]["persistence_confirmed"] != false
        || system["ok"] != true
        || system["output"]["kind"] != "table"
        || !system["operation_id"].is_null()
        || volume["output"]["records"] != json!([["offline", id]])
    {
        return Err(bad("T23 request first error or status query"));
    }
    for (blocked, code) in [
        (list, "Offline"),
        (shutdown, "ShuttingDown"),
        (reboot, "ShuttingDown"),
    ] {
        if blocked["ok"] != false
            || blocked["error"]["detail"]["stage"] != "Validate"
            || blocked["error"]["detail"]["code"] != code
        {
            return Err(bad("T23 offline operation was not rejected"));
        }
    }
    let details = json_lines(output, "RR:T10:DETAIL ")?;
    let serial = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let ([detail], [serial]) = (details.as_slice(), serial.as_slice()) else {
        return Err(bad("T23 original details count"));
    };
    let record = &detail["output"]["record"];
    if record["operation_id"] != id
        || record["error"] != *error
        || serial["output"]["record"] != *record
    {
        return Err(bad("T23 COM1 and workbench first errors differ"));
    }
    Ok(())
}
