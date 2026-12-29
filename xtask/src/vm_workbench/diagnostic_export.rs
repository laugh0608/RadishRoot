//! 候选 A2。宿主与来宾共用输入序列和回复判据，来宾另验真实帧、关机及独立盘面。
mod disk;
#[path = "../../../kernel/src/workbench/tests/diagnostic/scenario.rs"]
mod scenario;
mod trace;

use super::{Ppm, Session, Snapshot, bad, boot_id, cases, fields, json_lines, number, power};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat, vm_storage,
};
use scenario::{STEPS, Step};
use std::{fs, path::Path};

pub(crate) const MODE: &str = "a2-diagnostic-export";
struct ExportFacts {
    boot: String,
    volume: String,
    history: Vec<serde_json::Value>,
    created: (String, u64),
    replaced: (String, u64),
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
            "workbench::tests::diagnostic::host::scenario_trace",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ]),
    )?;
    fs::write(r.dir.join("a2-host.log"), &log)?;
    let one = |prefix: &str| {
        let mut lines = log.lines().filter_map(|line| line.strip_prefix(prefix));
        lines
            .next()
            .filter(|_| lines.next().is_none())
            .ok_or_else(|| bad(format!("A2 host expected one {prefix}")))
    };
    let boot = one("A2:HOST boot_id=")?;
    if boot != "01010101010101010101010101010101" || one("A2:KEPT ")?.as_bytes() != disk::KEEP {
        return Err(bad("A2 host identity or cancelled file changed"));
    }
    let replies = json_lines(&log, "A2:REPLY ")?;
    let facts = trace::check(&replies, boot)?;
    let rejected = trace::counterexamples(&replies, boot)?;
    r.record(&format!("a2_host_invalid_traces_rejected={rejected}"))?;
    for (name, _, mask) in TARGETS {
        let (_, heading) = title_mask(name);
        if one(&format!("A2:MASK {name} "))? != format!("{heading:016x} {mask:016x}") {
            return Err(bad(format!("A2 host title or target glyphs: {name}")));
        }
    }
    let created = one("A2:CREATED ")?.as_bytes();
    let replaced = one("A2:REPLACED ")?.as_bytes();
    disk::reports(&facts, created, replaced)?;
    for (name, bytes) in [("created", created), ("replaced", replaced)] {
        let path = r.dir.join(format!("a2-host-{name}.json"));
        fs::write(&path, bytes)?;
        crate::digest(&path, r)?;
    }
    r.record(&format!(
        "a2_host=pass backend=memory-fat replies={} title_target_pairs={} created={} created_bytes={} replaced={} replaced_bytes={} guest=not_run independent_disk=not_run",
        replies.len(), TARGETS.len(), facts.created.0, facts.created.1, facts.replaced.0, facts.replaced.1
    ))?;
    println!(
        "A2 host: workbench input, conflict, cancellation, overwrite, operations, explain and in-memory reports passed"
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
        "a2_input source={} sha256={source_sha} data={} prepared_sha256={before}",
        source.display(),
        data.display()
    ))?;
    // 进程正常退出、QMP 原因和串口/截图校验通过后，宿主才可读回。
    let output = vm::boot_workbench(r, m, machine, source, &data, false, MODE)?;
    let facts = trace::guest(&output, boot_id(&output)?)?;
    let after = vm_fat::sha(&data, r)?;
    if after == before || vm_fat::sha(source, r)? != source_sha {
        return Err(bad("A2 DATA unchanged or source image changed"));
    }
    vm_fat::outside_unchanged(source, &data, m)?;
    disk::verify(c, r, m, &data, &facts)?;
    r.record(&format!("a2_workbench=pass boot_id={} data_sha256={after} outside_DATA=unchanged source=unchanged natural_shutdown=verified", facts.boot))?;
    println!(
        "A2 guest: workbench export, cancellation, overwrite, queries, guest shutdown and independent FAT/JSON passed"
    );
    Ok(())
}

impl Session {
    pub(super) fn diagnostic_export_poll(&mut self, frame: &str) -> Result<bool> {
        if fields(frame)?.get("power") == Some(&"failed") {
            return Err(bad("A2 shutdown blocked"));
        }
        if self.power_done {
            return Ok(false);
        }
        for &step in STEPS {
            match step {
                Step::FocusExport => {
                    for _ in 0..32 {
                        self.tap("tab")?;
                        if fields(&self.state()?)?.get("focus") == Some(&"DiagnosticExport") {
                            break;
                        }
                    }
                    self.wait_for_focus("DiagnosticExport")?;
                }
                Step::Click(x, y) => self.click(x.into(), y.into())?,
                Step::Tab => self.tap("tab")?,
                Step::Enter => self.tap("ret")?,
                Step::Escape => self.tap("esc")?,
                Step::Text(text) => self.type_text(text)?,
                Step::Explain(index) => {
                    let output = super::read_serial(&self.serial)?;
                    let replies = json_lines(&output, "RR:T10:REPLY ")?;
                    let id = replies
                        .get(index)
                        .and_then(|r| r["operation_id"].as_str())
                        .ok_or_else(|| bad("A2 missing operation for explain"))?;
                    let boot = format!("{:032x}", u128::from_be_bytes(boot_id(&output)?));
                    if id != format!("{boot}:{}", trace::WRITE_IDS[index]) {
                        return Err(bad("A2 unexpected operation before explain"));
                    }
                    self.type_text(&format!("explain {id}"))?;
                }
                Step::Check(name, focus, results, generation) => {
                    self.wait(|s| ready(s, focus, results, generation))
                        .map_err(|e| bad(format!("A2 {name}: {e}")))?;
                    self.snapshot(name)?;
                }
            }
        }
        self.command("shutdown", 10)?;
        self.power_done = true;
        Ok(false)
    }
}

fn ready(frame: &str, focus: &str, results: usize, generation: u64) -> Result<bool> {
    let f = fields(frame)?;
    Ok(f.get("focus") == Some(&focus)
        && number(&f, "results")? == results as u64
        && number(&f, "list_generation")? == generation
        && number(&f, "entries")? == if generation == 0 { 2 } else { 3 }
        && number(&f, "list_ok")? == 1
        && number(&f, "pending")? == 0
        && number(&f, "left")? == 0)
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
        return Err(bad("A2 guest boot identity"));
    }
    trace::guest(output, boot)?;
    let Some((initial, rest)) = snapshots.split_first() else {
        return Err(bad("A2 missing initial frame"));
    };
    if initial.name != "workbench-initial" || !ready(&initial.frame, "Input", 0, 0)? {
        return Err(bad("A2 unexpected initial workbench state"));
    }
    let mut previous = number(&fields(&initial.frame)?, "generation")?;
    let mut frames = rest.iter();
    for &step in STEPS {
        if let Step::Check(name, focus, results, generation) = step {
            let shot = frames
                .next()
                .ok_or_else(|| bad(format!("A2 missing frame: {name}")))?;
            let f = fields(&shot.frame)?;
            let current = number(&f, "generation")?;
            if shot.name != name
                || !ready(&shot.frame, focus, results, generation)?
                || current <= previous
                || number(&f, "resets")? != 0
                || number(&f, "evicted")? != 0
                || (name == "a2-invalid" && f.get("notice") != Some(&"InputInvalid"))
                || (name == "a2-open"
                    && (number(&f, "releases")? < 2 || number(&f, "button_releases")? != 0))
                || (name == "a2-target" && number(&f, "button_releases")? != 1)
            {
                return Err(bad(format!("A2 frame mismatch: {name}")));
            }
            previous = current;
        }
    }
    if frames.next().is_some() {
        return Err(bad("A2 extra frame"));
    }
    Ok(())
}

// 10x20.bdf 独立字形掩码，按屏幕从上至下逐行计算 FNV-1a。对话框左上角 (272,308)。
const TARGETS: [(&str, &str, u64); 4] = [
    ("a2-target", "/data/new report.json", 0x1e4e82848c72f96f),
    ("a2-cancel", "/data/keep.json", 0xbb156261aabdffc4),
    ("a2-conflict", "/data/replace.json", 0x11b94bbdd385b806),
    ("a2-confirm", "/data/replace.json", 0x11b94bbdd385b806),
];

fn title_mask(name: &str) -> (&'static str, u64) {
    if name == "a2-target" {
        ("Export diagnostics to", 0xcc2121fca30b3afa)
    } else {
        ("Replace diagnostic export?", 0x5690e86aec4b700f)
    }
}

pub(super) fn pixels(image: &Ppm, name: &str) -> Result<()> {
    if let Some(&(_, target, expected)) = TARGETS.iter().find(|t| t.0 == name) {
        let (title, mask) = title_mask(name);
        if image.glyph_mask(280, 314, title, [32, 47, 42])? != mask
            || image.glyph_mask(280, 336, target, [32, 47, 42])? != expected
        {
            return Err(bad(format!("A2 missing title or displayed target: {name}")));
        }
    }
    Ok(())
}

#[test]
fn only_a_settled_frame_with_the_expected_focus_and_generation_can_advance() {
    let frame = "RR:T10:FRAME focus=DialogCancel results=2 list_generation=1 entries=3 list_ok=1 pending=0 left=0";
    let matches = |s: &str| ready(s, "DialogCancel", 2, 1);
    assert!(matches(frame).unwrap());
    for (old, new) in [
        ("DialogCancel", "DialogConfirm"),
        ("results=2", "results=1"),
        ("list_generation=1", "list_generation=0"),
        ("entries=3", "entries=2"),
        ("list_ok=1", "list_ok=0"),
        ("pending=0", "pending=1"),
        ("left=0", "left=1"),
    ] {
        assert!(!matches(&frame.replace(old, new)).unwrap(), "{old}");
    }
    assert!(matches(&format!("{frame} pending=1")).is_err());
}
