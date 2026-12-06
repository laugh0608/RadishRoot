//! AT18 在同一可写 DATA 上核对空闲和真实分块复制期间的输入延迟。
use super::{
    Session, Snapshot, bad, copy_progress, demo, fields, json_lines, measurement, number, power,
};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat::{self, FatCheck},
    vm_graphics::read_serial,
    vm_storage,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const LENGTH: usize = 6 * 1024 * 1024 + 17;
const COPY_COMMAND: &[u8] = b"cp source.bin clone.bin\r";
// 初始挂载和目录查询占用前两条操作记录。
const COPY_OPERATION: u64 = 3;
const IDLE: &str = "at18-idle";
const COPY: &str = "at18-copy";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Copy,
}

impl Phase {
    pub(super) fn from_mode(mode: &str) -> Option<Self> {
        match mode {
            IDLE => Some(Self::Idle),
            COPY => Some(Self::Copy),
            _ => None,
        }
    }

    pub(super) fn mode(self) -> &'static str {
        match self {
            Self::Idle => IDLE,
            Self::Copy => COPY,
        }
    }

    pub(super) fn sample(self, frame: &BTreeMap<&str, &str>, previous_bytes: u64) -> Result<u64> {
        let operation = number(frame, "copy_operation")?;
        let bytes = number(frame, "copy_bytes")?;
        let valid = match self {
            Self::Idle => operation == 0 && bytes == 0,
            Self::Copy => {
                operation == COPY_OPERATION
                    && (1..LENGTH as u64).contains(&bytes)
                    && bytes >= previous_bytes
            }
        };
        if !valid
            || number(frame, "single")? != 0
            || number(frame, "terminal")? != 1
            || frame.get("notice") != Some(&"Ready")
            || number(frame, "list_ok")? != 1
            || number(frame, "entries")? != 1
            || number(frame, "list_generation")? != 0
        {
            return Err(bad(format!(
                "{} sample outside workload or original directory: {frame:?}",
                self.mode()
            )));
        }
        Ok(bytes)
    }
}

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, r)?;
    let check_files = |r: &mut Runner, mode, after| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: copy_progress::fixture(LENGTH, after),
                directories: vec![],
            },
        )
    };
    check_files(r, "prepare", false)?;
    let before = vm_fat::sha(&data, r)?;
    let host = r.run(Command::new("uname").arg("-smr"))?;
    let mut exceeded = Vec::new();
    for phase in [Phase::Idle, Phase::Copy] {
        let mode = phase.mode();
        r.record(&format!(
            "at18_phase={mode} source_bytes={LENGTH} data_sha256_before={before}"
        ))?;
        let load_before = r.run(&mut Command::new("uptime"))?;
        let output = vm::boot_workbench_scenario(
            r,
            m,
            machine,
            BootSpec {
                boot_disk: source,
                data_disk: Some(&data),
                readonly: false,
                mode: measurement::MODE,
            },
            mode,
        )?;
        let load_after = r.run(&mut Command::new("uptime"))?;
        let mut report = measurement::analyze(&output, Some(phase))?;
        let after = vm_fat::sha(&data, r)?;
        report["host"] = json!({
            "system": host.trim(),
            "load_before": load_before.trim(),
            "load_after": load_after.trim(),
            "qemu_version": m.get("qemu_version")?,
            "machine": m.get("machine")?,
            "accelerator": "tcg",
            "guest_cpus": m.number("cpus")?,
            "guest_memory_mib": m.number("memory_mib")?,
        });
        report["disk"] = json!({
            "source_bytes": LENGTH,
            "data_sha256_before": before,
            "data_sha256_after": after,
        });
        if phase == Phase::Copy {
            let replies = json_lines(&output, "RR:CONSOLE:REPLY ")?;
            report["copy_result"] = replies
                .into_iter()
                .next()
                .ok_or_else(|| bad("AT18 missing copy result"))?;
        }
        fs::write(
            r.dir.join(format!("{mode}.json")),
            serde_json::to_vec_pretty(&report).map_err(|e| bad(e.to_string()))?,
        )?;
        if (phase == Phase::Idle) != (before == after) {
            return Err(bad(format!("{mode} unexpected DATA digest after shutdown")));
        }
        let p95 = report["latency"]["p95_ns"]
            .as_u64()
            .ok_or_else(|| bad("AT18 missing P95"))?;
        r.record(&format!(
            "at18_phase={mode} samples={} p95_ns={p95} data_sha256_after={after}",
            measurement::COUNT
        ))?;
        println!(
            "{mode}: {} samples, P95 {:.3} ms",
            measurement::COUNT,
            p95 as f64 / 1_000_000.
        );
        if p95 > measurement::P95_LIMIT_NS {
            exceeded.push(format!("{mode}={p95}"));
        }
    }
    check_files(r, "verify", true)?;
    vm_fat::outside_unchanged(source, &data, m)?;
    if !exceeded.is_empty() {
        return Err(bad(format!(
            "AT18 P95 exceeds {} ns: {}",
            measurement::P95_LIMIT_NS,
            exceeded.join(", ")
        )));
    }
    r.record("at18=pass independent_fat=exact outside_DATA=unchanged")
}

impl Session {
    pub(super) fn latency_poll(&mut self, phase: Phase) -> Result<bool> {
        if self.power_done {
            return Ok(false);
        }
        self.wait_for_file_count(1)?;
        let mut receipts = 0;
        if phase == Phase::Copy {
            self.console_input_batched(COPY_COMMAND.to_vec(), 8)?;
            fs::rename(
                self.directory.join("console-input.bin"),
                self.directory.join("copy-input.bin"),
            )?;
            receipts = COPY_COMMAND.len();
            self.wait(|s| {
                let frame = fields(s)?;
                Ok(number(&frame, "copy_operation")? == COPY_OPERATION
                    && number(&frame, "copy_bytes")? > 0)
            })?;
        }
        self.measurement_steps()?;
        if phase == Phase::Copy {
            self.wait_until(self.deadline, |s| {
                Ok(number(&fields(s)?, "copy_operation")? == 0)
            })?;
            let output = read_serial(&self.serial)?;
            let replies = json_lines(&output, "RR:CONSOLE:REPLY ")?;
            if let [copy] = replies.as_slice()
                && copy["ok"] == false
            {
                return Err(bad(format!("AT18 copy failed: {}", copy["error"])));
            }
            self.wait_for_file_count(2)?;
            self.wait_for_visible("clone.bin", 1)?;
        }
        loop {
            let serial = read_serial(&self.serial)?;
            if let Some(line) = serial.lines().rfind(|l| l.starts_with("RR:T07:IDLE "))
                && number(&fields(line)?, "raw_received")? == 3 * measurement::COUNT as u64
            {
                break;
            }
            if Instant::now() >= self.deadline {
                return Err(bad("AT18 final keyboard receipts deadline"));
            }
            thread::sleep(Duration::from_millis(20));
        }
        self.power_done = true;
        self.console_input_batched_after(b"shutdown\r".to_vec(), 8, receipts)?;
        Ok(false)
    }
}

pub(super) fn validate(
    output: &str,
    boot: [u8; 16],
    frames: &[Snapshot],
    phase: Phase,
) -> Result<()> {
    measurement::verify_frames(frames)?;
    // 掩码按 FONT_10X20 上游 10x20.bdf 的字形位图独立计算。
    for frame in &frames[1..] {
        demo::ink(
            frame,
            14,
            152,
            "source.bin",
            [32, 47, 42],
            0xd10bc11c5996611c,
        )?;
        if phase == Phase::Copy {
            demo::ink(
                frame,
                12,
                60,
                "Copy #3  Copy",
                [91, 108, 99],
                0xb822719e45a9749e,
            )?;
        }
    }
    let replies = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let power = match (phase, replies.as_slice()) {
        (Phase::Idle, [power]) => power,
        (Phase::Copy, [copy, power]) => {
            let id = format!("{:032x}:{COPY_OPERATION}", u128::from_be_bytes(boot));
            if copy["ok"] != true
                || copy["operation_id"] != id
                || copy["command_id"] != 1
                || copy["output"]["kind"] != "copied"
                || copy["output"]["bytes"] != LENGTH
                || copy["output"]["overwritten"] != false
                || copy["output"]["reference"]["generation"] != 1
                || copy["output"]["reference"]["path"] != "/data/clone.bin"
            {
                return Err(bad("AT18 copy identity, length or committed reference"));
            }
            power
        }
        _ => return Err(bad("AT18 COM1 reply count")),
    };
    power::validate_request(output, power, "Shutdown")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_samples_require_the_same_unfinished_operation_and_committed_directory() {
        let mut frame = fields("RR:T10:FRAME copy_operation=3 copy_bytes=32768 single=0 terminal=1 notice=Ready list_ok=1 entries=1 list_generation=0").unwrap();
        assert_eq!(Phase::Copy.sample(&frame, 4096).unwrap(), 32768);
        assert!(Phase::Idle.sample(&frame, 0).is_err());
        assert!(Phase::Copy.sample(&frame, 65536).is_err());
        let length = LENGTH.to_string();
        for (field, value) in [
            ("copy_operation", "0"),
            ("copy_operation", "4"),
            ("copy_bytes", "0"),
            ("copy_bytes", length.as_str()),
            ("list_generation", "1"),
            ("single", "1"),
        ] {
            let original = frame.insert(field, value).unwrap();
            assert!(Phase::Copy.sample(&frame, 0).is_err(), "{field}={value}");
            frame.insert(field, original);
        }
    }
}
