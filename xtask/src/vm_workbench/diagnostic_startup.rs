//! A2 启动首错。两个普通内核来宾各自从只读引导盘启动，使用不同故障副本。
mod markers;
mod trace;

use super::{
    Ppm, Session, Snapshot, bad, boot_id,
    diagnostic_rejection::{self as shared, scenario::Case},
};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat, vm_storage,
};
use std::path::Path;

pub(crate) const NO_VOLUME: &str = "a2-diagnostic-no-volume";
pub(crate) const MOUNT_FAILURE: &str = "a2-diagnostic-mount-failure";
const MODES: [&str; 2] = [NO_VOLUME, MOUNT_FAILURE];

pub(crate) fn is_case(mode: &str) -> bool {
    MODES.contains(&mode)
}

fn scenario(mode: &str) -> Result<Case> {
    match mode {
        NO_VOLUME => Ok(Case::NoVolume),
        MOUNT_FAILURE => Ok(Case::MountFailure),
        _ => Err(bad("unknown A2 startup scenario")),
    }
}

pub(crate) fn host(c: &Context, r: &mut Runner) -> Result<()> {
    for mode in MODES {
        let case = scenario(mode)?;
        let log = shared::host_log(c, r, case)?;
        let boot = shared::HOST_BOOT;
        let rows = shared::read_rows(&log, case.prefix(), &[1, 2])?;
        trace::check(case, &rows, boot)?;
        let glyphs = shared::host_frames(case, &log, 0)?;
        let rejected = trace::counterexamples(case, &rows, boot)?;
        r.record(&format!(
            "a2_startup_host=pass case={mode} backend=memory-fat frames={} glyphs={glyphs} replies=6 details=2 \
            first={boot}:1 export_rejected={boot}:3 shutdown_rejected={boot}:4 operations=4 \
            invalid_traces_rejected={rejected} guest=not_run independent_disk=not_run",
            shared::checkpoints(case).count()
        ))?;
    }
    println!(
        "A2 startup host: both failure identities, details, export and shutdown refusal verified"
    );
    Ok(())
}

fn unchanged(source: &str, after_source: &str, before: &str, after: &str) -> Result<()> {
    if source == before || source != after_source || before != after {
        return Err(bad(
            "startup missing fault or changed source or fault image",
        ));
    }
    Ok(())
}

pub(crate) fn execute(
    _c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let source_sha = vm_fat::sha(source, r)?;
    let mut previous = None;
    for mode in MODES {
        let case = scenario(mode)?;
        let data = vm_storage::clone_sparse(source, r)?;
        let readonly = case == Case::NoVolume;
        if readonly {
            vm_storage::corrupt_gpt(source, &data, vm_storage::GptFault::Both)?;
        } else {
            vm_fat::corrupt_sector_size(&data, m)?;
            vm_storage::verify_bpb_fault(source, &data, m)?;
        }
        let before = vm_fat::sha(&data, r)?;
        if source_sha == before {
            return Err(bad("startup unchanged fault fixture"));
        }
        r.record(&format!(
            "a2_startup_input case={mode} source={} sha256={source_sha} data={} readonly={readonly} \
            fault_diff=verified prepared_sha256={before}",
            source.display(),data.display()
        ))?;
        let output = vm::boot_workbench(r, m, machine, source, &data, readonly, mode)?;
        // interactive 只有在到达观察点并等待该子进程退出后才返回。两场均无正常关机。
        let after = vm_fat::sha(&data, r)?;
        let after_source = vm_fat::sha(source, r)?;
        r.record(&format!(
            "a2_startup_exit case={mode} host_reaped=true shutdown=blocked source_sha256={after_source} data_sha256={after}"
        ))?;
        unchanged(&source_sha, &after_source, &before, &after)?;
        let boot = u128::from_be_bytes(boot_id(&output)?);
        if previous.replace(boot) == Some(boot) {
            return Err(bad("startup duplicate boot identity"));
        }
        r.record(&format!(
            "a2_startup_workbench=pass case={mode} boot_id={boot:032x} frames={} \
            first={boot:032x}:1 export_rejected={boot:032x}:3 shutdown_rejected={boot:032x}:4 source=unchanged data=unchanged",
            shared::checkpoints(case).count()
        ))?;
    }
    println!(
        "A2 startup guests: separate boot failures, refused exports, host stops and disk digests verified"
    );
    Ok(())
}

impl Session {
    pub(super) fn diagnostic_startup_poll(&mut self, frame: &str) -> Result<bool> {
        self.rejection_steps(scenario(&self.mode)?, frame)?;
        Ok(true)
    }
}

pub(super) fn first_id(case: Case, output: &str) -> Result<String> {
    let boot = format!("{:032x}", u128::from_be_bytes(boot_id(output)?));
    let rows = shared::read_rows(output, "RR:T10:", &[1, 2])?;
    trace::first_id(case, &rows, &boot)
}

pub(super) fn validate_guest(
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    mode: &str,
) -> Result<()> {
    let case = scenario(mode)?;
    if boot_id(output)? != boot
        || output
            .lines()
            .filter(|l| l.starts_with("RR:CONSOLE:READY "))
            .count()
            != 1
    {
        return Err(bad("startup boot identity"));
    }
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    markers::check(case, output, &boot)?;
    shared::input(case, output, &boot)?;
    trace::check(case, &shared::read_rows(output, "RR:T10:", &[1, 2])?, &boot)?;
    shared::snapshots(case, snapshots)
}

pub(super) fn pixels(image: &Ppm, name: &str, mode: &str) -> Result<()> {
    shared::guest_pixels(scenario(mode)?, image, name, 0)
}

#[cfg(test)]
mod tests;
