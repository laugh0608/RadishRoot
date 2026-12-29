//! A2 文件区的 FileSync 故障专项。只有观测完整拒绝与恢复序列并回收来宾后才核验盘面。
mod disk;
mod pixels;
#[path = "../../../kernel/src/workbench/tests/diagnostic/file_sync/scenario.rs"]
mod scenario;
mod trace;

use super::{Ppm, Session, Snapshot, bad, boot_id, cases, fields, json_lines, number, read_serial};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat, vm_storage,
};
use scenario::{STEPS, Step};
use std::{fs, path::Path};

pub(crate) const MODE: &str = "a2-diagnostic-file-sync";
pub(crate) const FAULT: &str = "t10-file-sync";

#[derive(Clone, Copy)]
struct Checkpoint {
    name: &'static str,
    focus: &'static str,
    results: usize,
    clicks: u64,
}

impl Checkpoint {
    fn matches(self, frame: &str) -> Result<bool> {
        let f = fields(frame)?;
        let failed = self.results > 0;
        Ok(f.get("focus") == Some(&self.focus)
            && number(&f, "results")? == self.results as u64
            && number(&f, "details")? == u64::from(self.focus == "CloseDetails")
            && number(&f, "button_releases")? == self.clicks
            && number(&f, "entries")? == u64::from(!failed)
            && number(&f, "list_ok")? == u64::from(!failed)
            && number(&f, "list_generation")? == u64::from(failed)
            && number(&f, "change")? == if failed { 3 } else { 0 }
            && f.get("update") == Some(&if failed { "failed" } else { "idle" })
            && f.get("power") == Some(&"running")
            && number(&f, "pending")? == 0
            && number(&f, "left")? == 0
            && number(&f, "resets")? == 0
            && number(&f, "evicted")? == 0)
    }
}

fn checkpoints() -> impl Iterator<Item = Checkpoint> {
    let mut clicks = 0;
    std::iter::once(Checkpoint {
        name: "workbench-initial",
        focus: "Input",
        results: 0,
        clicks,
    })
    .chain(STEPS.iter().filter_map(move |&step| match step {
        Step::Click(..) => {
            clicks += 1;
            None
        }
        Step::Check(name, focus, results) => Some(Checkpoint {
            name,
            focus,
            results,
            clicks,
        }),
        _ => None,
    }))
}

fn host_frames(log: &str, bytes: u64) -> Result<usize> {
    let mut frames = log.lines().filter(|s| s.starts_with("FS:FRAME "));
    let mut masks = log.lines().filter_map(|s| s.strip_prefix("FS:INK "));
    let mut glyphs = 0;
    for cp in checkpoints() {
        let line = frames
            .next()
            .ok_or_else(|| bad("FileSync missing host frame"))?;
        if fields(line)?.get("name") != Some(&cp.name) || !cp.matches(line)? {
            return Err(bad(format!("FileSync host checkpoint {}", cp.name)));
        }
        if !scenario::probes(cp.name).is_empty() {
            let mut words = masks
                .next()
                .ok_or_else(|| bad("FileSync missing host masks"))?
                .split_whitespace();
            if words.next() != Some(cp.name) {
                return Err(bad("FileSync host mask order"));
            }
            let hashes = words
                .map(|w| u64::from_str_radix(w, 16).map_err(|_| bad("FileSync malformed mask")))
                .collect::<Result<Vec<_>>>()?;
            pixels::check(cp.name, bytes, &hashes)?;
            glyphs += hashes.len();
        }
    }
    if frames.next().is_some() || masks.next().is_some() {
        return Err(bad("FileSync extra host frame or masks"));
    }
    Ok(glyphs)
}

pub(crate) fn host(c: &Context, r: &mut Runner) -> Result<()> {
    let log = r.run(
        c.cargo(&[
            "test",
            "--locked",
            "--offline",
            "-p",
            "radishroot-kernel",
            "--lib",
            "--target",
            &c.host,
        ])
        .arg("--target-dir")
        .arg(r.dir.join("checks"))
        .args([
            "--",
            "workbench::tests::diagnostic::file_sync::scenario_trace",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ]),
    )?;
    let path = r.dir.join("a2-filesync-host.log");
    fs::write(&path, &log)?;
    crate::digest(&path, r)?;
    let boots = log
        .lines()
        .filter_map(|l| l.strip_prefix("FS:BOOT "))
        .collect::<Vec<_>>();
    let [boot] = boots.as_slice() else {
        return Err(bad("FileSync missing or duplicate host scenario"));
    };
    if *boot != "01010101010101010101010101010101" {
        return Err(bad("FileSync host identity"));
    }
    let rows = trace::read(&log, "FS:")?;
    let bytes = trace::check(&rows, boot)?;
    let glyphs = host_frames(&log, bytes)?;
    let rejected = trace::counterexamples(&rows, boot)?;
    r.record(&format!(
        "a2_filesync_host=pass backend=memory-fat frames={} glyphs={glyphs} replies=7 details=2 operations=6 \
         first={boot}:3 accepted_bytes={bytes} persistence=unknown offline={boot}:5 shutdown_rejected={boot}:6 \
         invalid_traces_rejected={rejected} guest=not_run independent_disk=not_run",
        checkpoints().count()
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
        checkpoints().count()
    ))?;
    println!(
        "A2 FileSync guest: failure evidence, offline rejection, host termination and independent FAT residue verified"
    );
    Ok(())
}

impl Session {
    pub(super) fn diagnostic_failure_poll(&mut self, frame: &str) -> Result<bool> {
        let mut checks = checkpoints();
        if !checks.next().unwrap().matches(frame)? {
            return Err(bad("FileSync unexpected initial state"));
        }
        for &step in STEPS {
            match step {
                Step::Click(x, y) => self.click(x.into(), y.into())?,
                Step::Park => self.move_pointer(750, 68)?,
                Step::Type(text) => self.type_text(text)?,
                Step::Enter => self.tap("ret")?,
                Step::Escape => self.tap("esc")?,
                Step::ExplainFirst => {
                    let output = read_serial(&self.serial)?;
                    let replies = json_lines(&output, "RR:T10:REPLY ")?;
                    let id = replies
                        .first()
                        .and_then(|r| r["operation_id"].as_str())
                        .ok_or_else(|| bad("FileSync missing export ID"))?;
                    if id != format!("{:032x}:3", u128::from_be_bytes(boot_id(&output)?)) {
                        return Err(bad("FileSync foreign export ID"));
                    }
                    self.type_text(&format!("explain {id}"))?;
                }
                Step::Check(..) => {
                    let cp = checks.next().unwrap();
                    self.wait(|s| cp.matches(s))
                        .map_err(|e| bad(format!("FileSync {}: {e}", cp.name)))?;
                    self.snapshot(cp.name)?;
                }
            }
        }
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
    if snapshots.len() != checkpoints().count() {
        return Err(bad("FileSync snapshot count"));
    }
    let mut previous = 0;
    for (cp, shot) in checkpoints().zip(snapshots) {
        let generation = number(&fields(&shot.frame)?, "generation")?;
        if shot.name != cp.name || !cp.matches(&shot.frame)? || generation <= previous {
            return Err(bad(format!("FileSync guest checkpoint {}", cp.name)));
        }
        previous = generation;
    }
    Ok(())
}

pub(super) fn pixels(image: &Ppm, name: &str, output: &str) -> Result<()> {
    if scenario::probes(name).is_empty() {
        return Ok(());
    }
    pixels::guest(image, name, first_accepted(output)?)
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
