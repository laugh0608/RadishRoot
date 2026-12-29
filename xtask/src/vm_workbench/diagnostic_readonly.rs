//! A2 只读卷与输入边界。普通内核，单次只读启动，确认自然关机后再读盘。
mod trace;

use super::{
    Ppm, Session, Snapshot, bad, boot_id, cases,
    diagnostic_rejection::{
        self as shared,
        scenario::{Case, Step, readonly::KEEP},
    },
    fields, power,
};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage,
};
use std::{fs, path::Path};

pub(crate) const MODE: &str = "a2-diagnostic-readonly";
const CASE: Case = Case::ReadOnly;

pub(crate) fn host(c: &Context, r: &mut Runner) -> Result<()> {
    let log = shared::host_log(c, r, CASE)?;
    let rows = shared::read_rows(&log, CASE.prefix(), &[1])?;
    trace::check(&rows, shared::HOST_BOOT)?;
    let glyphs = shared::host_frames(CASE, &log, 0)?;
    let rejected = trace::counterexamples(&rows, shared::HOST_BOOT)?;
    let invalid = shared::checkpoints(CASE)
        .filter(|c| c.name.starts_with("ro-invalid-"))
        .count();
    r.record(&format!(
        "a2_readonly_host=pass backend=memory-fat readonly=true frames={} glyphs={glyphs} invalid_inputs={invalid} pointer_cancel=1 \
         replies=5 details=1 denied={}:3 written_bytes=0 shutdown=prepared invalid_traces_rejected={rejected} \
         guest=not_run independent_disk=not_run",
        shared::checkpoints(CASE).count(),
        shared::HOST_BOOT
    ))?;
    println!(
        "A2 readonly host: invalid paths, pointer cancel, rejection, details, history and shutdown preparation verified"
    );
    Ok(())
}

fn unchanged(source: &str, source_after: &str, before: &str, after: &str) -> Result<()> {
    if source_after != source || before != after {
        return Err(bad("readonly source or prepared disk changed"));
    }
    if source == before {
        return Err(bad("readonly missing seed change"));
    }
    Ok(())
}

fn listing(paths: &str) -> Result<()> {
    if paths != "::/keep.json\n" {
        return Err(bad("readonly duplicate or unexpected path"));
    }
    Ok(())
}

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let source_sha = vm_fat::sha(source, r)?;
    let data = vm_storage::clone_sparse(source, r)?;
    let tools = |r: &mut Runner, mode| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: vec![Expected {
                    id: "keep",
                    path: "keep.json".into(),
                    bytes: KEEP.to_vec(),
                }],
                directories: vec![],
            },
        )
    };
    tools(r, "prepare")?;
    vm_fat::outside_unchanged(source, &data, m)?;
    let before = vm_fat::sha(&data, r)?;
    r.record(&format!(
        "a2_readonly_input source={} sha256={source_sha} data={} prepared_sha256={before}",
        source.display(),
        data.display()
    ))?;
    // 预置是唯一一次可写访问。boot_workbench 已检查退出状态、QMP 原因和串口电源顺序。
    let output = vm::boot_workbench(r, m, machine, source, &data, true, MODE)?;
    let after = vm_fat::sha(&data, r)?;
    let source_after = vm_fat::sha(source, r)?;
    unchanged(&source_sha, &source_after, &before, &after)?;
    let readback = tools(r, "verify")?;
    listing(&fs::read_to_string(readback.join("paths.txt"))?)?;
    let boot = u128::from_be_bytes(boot_id(&output)?);
    r.record(&format!(
        "a2_readonly_workbench=pass boot_id={boot:032x} frames={} denied={boot:032x}:3 shutdown={boot:032x}:4 \
         natural_shutdown=verified host_replay=verified source=unchanged data_sha256={after} keep=exact fsck_exit=0",
        shared::checkpoints(CASE).count()
    ))?;
    println!(
        "A2 readonly guest: input, refusal, natural shutdown, disk identities and independent FAT verified"
    );
    Ok(())
}

impl Session {
    pub(super) fn diagnostic_readonly_poll(&mut self, frame: &str) -> Result<bool> {
        if fields(frame)?.get("power") == Some(&"failed") {
            return Err(bad("readonly shutdown blocked"));
        }
        if !self.power_done {
            self.rejection_steps(CASE, frame)?;
            self.command("shutdown", 5)?;
            self.power_done = true;
        }
        Ok(false)
    }
}

fn startup(output: &str, boot: &str) -> Result<()> {
    let markers = [
        "RR:T08:DEFAULT",
        "RR:T08:FAIL",
        "RR:T07:ENTER ",
        "RR:T07:INJECT ",
        "RR:T10:INJECTION ",
        "RR:T11:PAGE ",
        "RR:T11:ITEM ",
        "RR:CONSOLE:REPLY ",
    ];
    let initial = format!(
        "RR:T08:DEFAULT entries=1 more=0 readonly=1 generation=0 operation=1 boot_id={boot}"
    );
    if !output
        .lines()
        .filter(|line| markers.iter().any(|p| line.starts_with(p)))
        .eq([
            initial.as_str(),
            "RR:T07:ENTER case=normal",
            "RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=1",
            "RR:T11:ITEM query=2 name=6b6565702e6a736f6e",
        ])
    {
        return Err(bad(
            "readonly startup, seed file, injection or unexpected refresh",
        ));
    }
    Ok(())
}

// 同一个 InputInvalid 帧无法区分空白、冒号和越卷。按实际消费顺序核对字符及提交、退出和点击。
fn expected_input(boot: &str) -> Vec<String> {
    let mut events = vec![];
    let text = |s: &str| {
        s.chars()
            .map(|ch| format!("text {}", ch as u32))
            .collect::<Vec<_>>()
    };
    for &step in CASE.steps() {
        match step {
            Step::Click(..) => events.extend(["button 1".into(), "button 0".into()]),
            Step::Enter => events.push("key enter 0 0".into()),
            Step::Escape => events.push("key escape 0 0".into()),
            Step::Type(s) => events.extend(text(s)),
            Step::ExplainFirst => events.extend(text(&format!("explain {boot}:3"))),
            Step::Park | Step::Check(..) => (),
        }
    }
    events.extend(text("shutdown"));
    events.push("key enter 0 0".into());
    events
}

fn input(output: &str, boot: &str) -> Result<()> {
    let events = output
        .lines()
        .filter_map(|l| l.strip_prefix("RR:T10:STEP "))
        .filter(|s| {
            s.starts_with("text ")
                || s.starts_with("button ")
                || s.starts_with("key enter 0 ")
                || s.starts_with("key escape 0 ")
        });
    if !events.eq(expected_input(boot)) {
        return Err(bad("readonly consumed input differs from the scenario"));
    }
    Ok(())
}

pub(super) fn validate_guest(output: &str, boot: [u8; 16], snapshots: &[Snapshot]) -> Result<()> {
    cases::live_device(output, true)?;
    if boot_id(output)? != boot
        || output
            .lines()
            .filter(|s| s.starts_with("RR:CONSOLE:READY "))
            .count()
            != 1
    {
        return Err(bad("readonly boot identity"));
    }
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    startup(output, &boot)?;
    input(output, &boot)?;
    let rows = shared::read_rows(output, "RR:T10:", &[1])?;
    trace::check(&rows, &boot)?;
    power::validate_request(output, &rows[5], "Shutdown")?;
    shared::snapshots(CASE, snapshots)
}

pub(super) fn pixels(image: &Ppm, name: &str) -> Result<()> {
    shared::guest_pixels(CASE, image, name, 0)
}

#[cfg(test)]
mod tests;
