//! 普通内核。通过第二个命令会话制造历史压力，在图形工作台验证诊断导出。
mod recording;
mod trace;

use super::{
    Ppm, Session, Snapshot, bad, boot_id, cases,
    diagnostic_rejection::{
        self as shared,
        scenario::{Case, capacity as scenario},
    },
    fields, json_lines, power, read_serial,
};
use crate::{boot_image::Manifest, config::Context, error::Result, process::Runner, vm::Machine};
use std::path::Path;

pub(crate) const MODE: &str = "a2-diagnostic-capacity";
const CASE: Case = Case::Capacity;

pub(crate) fn host(c: &Context, r: &mut Runner) -> Result<()> {
    let log = shared::host_log(c, r, CASE)?;
    let boot = shared::HOST_BOOT;
    let rows = shared::read_rows(&log, CASE.prefix(), &[])?;
    let uart = json_lines(&log, "HC:UART ")?;
    let bytes = trace::check(&rows, &uart, boot)?;
    let glyphs = shared::host_frames(CASE, &log, 0)?;
    let rejected = trace::counterexamples(&rows, &uart, boot)?;
    r.record(&format!(
        "a2_capacity_host=pass backend=memory-fat sessions=2 frames={} glyphs={glyphs} \
         console_commands=260 console_evicted=160 gui_commands=20 gui_history_evicted=0 \
         operations_evicted=5 results_evicted_before_shutdown=3 records_bytes={bytes} snapshot_limit=65536 \
         next={boot}:262 shutdown=prepared invalid_traces_rejected={rejected} guest=not_run independent_disk=not_run",
        shared::checkpoints(CASE).count()
    ))?;
    println!(
        "A2 capacity host: separate histories, eviction, unassigned ID and oversized snapshot verified"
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
        label: "capacity",
        mode: MODE,
        keep: scenario::KEEP,
        readonly: false,
    }
    .run(c, r, m, machine, source)?;
    r.record(&format!(
        "a2_capacity_workbench=pass boot_id={boot:032x} frames={} commands=20 console_commands=260 \
        console_evicted=160 operations_evicted=5 results_evicted_before_shutdown=3 oversize=verified \
        data_io_before_shutdown=unchanged shutdown={boot:032x}:262 natural_shutdown=verified \
        source=unchanged data_sha256={after} keep=exact fsck_exit=0",shared::checkpoints(CASE).count()
    ))?;
    println!(
        "A2 capacity guest: oversized snapshot, separated histories, shutdown and independent disk verified"
    );
    Ok(())
}

impl Session {
    pub(super) fn diagnostic_capacity_poll(&mut self, frame: &str) -> Result<bool> {
        if fields(frame)?.get("power") == Some(&"failed") {
            return Err(bad("capacity shutdown blocked"));
        }
        if !self.power_done {
            let before = self.data_io_counts()?;
            self.console_input_batched(recording::script(), 8)?;
            let output = read_serial(&self.serial)?;
            let boot = format!("{:032x}", u128::from_be_bytes(boot_id(&output)?));
            recording::console(&output, &boot)?;
            self.rejection_steps(CASE, frame)?;
            let after = self.data_io_counts()?;
            if before != after {
                return Err(bad(format!(
                    "capacity unexpected DATA I/O {before:?} -> {after:?}"
                )));
            }
            self.power_done = true;
            // 结果队列已满，按 results 等待会误认前一帧。由平台电源流程确认关机。
            self.type_text("shutdown")?;
            self.tap("ret")?;
        }
        Ok(false)
    }
}

pub(super) fn validate_guest(output: &str, boot: [u8; 16], snapshots: &[Snapshot]) -> Result<()> {
    cases::live_device(output, false)?;
    if boot_id(output)? != boot {
        return Err(bad("capacity boot identity"));
    }
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let uart = recording::console(output, &boot)?;
    let rows = shared::read_rows(output, "RR:T10:", &[])?;
    trace::check(&rows, &uart, &boot)?;
    shared::input(CASE, output, &boot)?;
    shared::snapshots(CASE, snapshots)?;
    recording::order(output, snapshots)?;
    power::validate_request(output, &rows[19], "Shutdown")
}

pub(super) fn pixels(image: &Ppm, name: &str) -> Result<()> {
    shared::guest_pixels(CASE, image, name, 0)
}

#[cfg(test)]
mod tests;
