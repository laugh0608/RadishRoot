//! A2 文件区的 FileSync 故障专项。只有观测完整拒绝与恢复序列并回收来宾后才核验盘面。
mod disk;
mod trace;

use super::diagnostic_rejection::{
    self as shared,
    scenario::{Case, file_sync as scenario},
};
use super::{Ppm, Session, Snapshot, bad, boot_id, cases};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat, vm_storage,
};
const CASE: Case = Case::FileSync;
use std::path::Path;

pub(crate) const MODE: &str = "a2-diagnostic-file-sync";
pub(crate) const FAULT: &str = "t10-file-sync";

pub(crate) fn host(c: &Context, r: &mut Runner) -> Result<()> {
    let log = shared::host_log(c, r, CASE)?;
    let boot = shared::HOST_BOOT;
    let rows = trace::read(&log, "FS:")?;
    let bytes = trace::check(&rows, boot)?;
    let glyphs = shared::host_frames(CASE, &log, bytes)?;
    let rejected = trace::counterexamples(&rows, boot)?;
    r.record(&format!(
        "a2_filesync_host=pass backend=memory-fat frames={} glyphs={glyphs} replies=7 details=2 operations=6 \
         first={boot}:3 accepted_bytes={bytes} persistence=unknown offline={boot}:5 shutdown_rejected={boot}:6 \
         invalid_traces_rejected={rejected} guest=not_run independent_disk=not_run",
        shared::checkpoints(CASE).count()
    ))?;
    println!(
        "A2 FileSync host: failed export, details, offline rejection, blocked shutdown and original record verified"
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
    let source_sha = vm_fat::sha(source, r)?;
    let data = vm_storage::clone_sparse(source, r)?;
    disk::prepare(c, r, m, &data)?;
    vm_fat::outside_unchanged(source, &data, m)?;
    let before = vm_fat::sha(&data, r)?;
    r.record(&format!(
        "a2_filesync_input source={} sha256={source_sha} data={} prepared_sha256={before}",
        source.display(),
        data.display()
    ))?;
    let output = vm::boot_workbench_scenario(
        r,
        m,
        machine,
        BootSpec {
            boot_disk: source,
            data_disk: Some(&data),
            readonly: false,
            mode: FAULT,
        },
        MODE,
    )?;
    // interactive 已验证观测终点并等待子进程退出。离线关机拒绝不构成正常关机。
    let boot = format!("{:032x}", u128::from_be_bytes(boot_id(&output)?));
    let bytes = first_accepted(&output)?;
    let after = vm_fat::sha(&data, r)?;
    r.record(&format!(
        "a2_filesync_exit host_reaped=true shutdown=blocked data_sha256={after}"
    ))?;
    if after == before || vm_fat::sha(source, r)? != source_sha {
        return Err(bad("FileSync missing DATA changes or altered source"));
    }
    vm_fat::outside_unchanged(source, &data, m)?;
    disk::verify(c, r, m, &data, bytes)?;
    r.record(&format!(
        "a2_filesync_workbench=pass boot_id={boot} frames={} first={boot}:3 accepted_bytes={bytes} \
         persistence=unknown offline={boot}:5 shutdown_rejected={boot}:6 source=unchanged outside_DATA=unchanged",
        shared::checkpoints(CASE).count()
    ))?;
    println!(
        "A2 FileSync guest: failure evidence, offline rejection, host termination and independent FAT residue verified"
    );
    Ok(())
}

impl Session {
    pub(super) fn diagnostic_failure_poll(&mut self, frame: &str) -> Result<bool> {
        self.rejection_steps(CASE, frame)?;
        Ok(true)
    }
}

fn injection(output: &str, boot: &str) -> Result<()> {
    let markers = [
        "RR:T10:INJECTION ",
        "RR:T08:DEFAULT",
        "RR:T07:ENTER ",
        "RR:T11:PAGE ",
        "RR:T11:ITEM ",
        "RR:T08:FAIL",
        "RR:T12:",
        "RR:CONSOLE:REPLY ",
    ];
    let observed = output
        .lines()
        .filter(|l| markers.iter().any(|prefix| l.starts_with(prefix)));
    // 仅列出 keep.json，编码与图形串口一致。刷新失败后不得发布新条目或平台电源请求。
    if !observed.eq([
        "RR:T10:INJECTION stage=FileSync mechanism=adapter-once",
        &format!(
            "RR:T08:DEFAULT entries=1 more=0 readonly=0 generation=0 operation=1 boot_id={boot}"
        ),
        &format!("RR:T07:ENTER case={FAULT}"),
        "RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=1",
        "RR:T11:ITEM query=2 name=6b6565702e6a736f6e",
        "RR:T11:PAGE query=4 generation=1 source=3 update=failed ok=0",
    ]) {
        return Err(bad("FileSync injection, startup, refresh or power gate"));
    }
    Ok(())
}

pub(super) fn validate_guest(output: &str, boot: [u8; 16], snapshots: &[Snapshot]) -> Result<()> {
    cases::live_device(output, false)?;
    if output
        .lines()
        .filter(|s| s.starts_with("RR:CONSOLE:READY "))
        .count()
        != 1
        || boot_id(output)? != boot
    {
        return Err(bad("FileSync boot identity"));
    }
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    injection(output, &boot)?;
    trace::check(&trace::read(output, "RR:T10:")?, &boot)?;
    shared::snapshots(CASE, snapshots)
}

pub(super) fn pixels(image: &Ppm, name: &str, output: &str) -> Result<()> {
    if scenario::probes(name).is_empty() {
        return Ok(());
    }
    shared::guest_pixels(CASE, image, name, first_accepted(output)?)
}

fn first_accepted(output: &str) -> Result<u64> {
    let first = output
        .lines()
        .find_map(|s| s.strip_prefix("RR:T10:REPLY "))
        .ok_or_else(|| bad("FileSync missing first reply"))?;
    trace::accepted(&serde_json::from_str(first).map_err(|_| bad("FileSync invalid first reply"))?)
}

#[cfg(test)]
mod tests;
