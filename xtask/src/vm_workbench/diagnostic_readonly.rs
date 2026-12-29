//! A2 只读卷与输入边界。普通内核，单次只读启动，确认自然关机后再读盘。
mod trace;

use super::{
    Ppm, Session, Snapshot, bad, boot_id, cases,
    diagnostic_rejection::{
        self as shared,
        scenario::{Case, readonly::KEEP},
    },
    fields, power,
};
use crate::{boot_image::Manifest, config::Context, error::Result, process::Runner, vm::Machine};
use std::path::Path;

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

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let (boot, after) = shared::seeded::Seeded {
        label: "readonly",
        mode: MODE,
        keep: KEEP,
        readonly: true,
    }
    .run(c, r, m, machine, source)?;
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
    shared::input(CASE, output, &boot)?;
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
