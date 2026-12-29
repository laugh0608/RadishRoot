//! 工作台导出被拒的共用观测。卷状态、命令结果与关机契约按场景区分。
mod pixels;
#[path = "../../../kernel/src/workbench/tests/diagnostic/rejection.rs"]
pub(super) mod scenario;
pub(super) mod seeded;

use super::{
    Ppm, Session, Snapshot, bad, boot_id, fields, json_lines, key_event, number, read_serial,
};
use crate::{config::Context, error::Result, process::Runner};
use scenario::{Case, Step, capacity};
use serde_json::Value;
use std::fs;

pub(super) const HOST_BOOT: &str = "01010101010101010101010101010101";

#[derive(Clone, Copy)]
pub(super) struct Checkpoint {
    case: Case,
    pub(super) name: &'static str,
    focus: &'static str,
    results: usize,
    clicks: u64,
}

impl Checkpoint {
    pub(super) fn matches(self, frame: &str) -> Result<bool> {
        let f = fields(frame)?;
        let failed = self.case == Case::FileSync && self.results > 0;
        let evicted = if self.case == Case::Capacity {
            self.results.saturating_sub(16)
        } else {
            0
        };
        let listed = !failed && !matches!(self.case, Case::NoVolume | Case::MountFailure);
        let notice = if self.name.starts_with("ro-invalid-") {
            "InputInvalid"
        } else {
            "Ready"
        };
        Ok(
            (self.case == Case::FileSync || f.get("notice") == Some(&notice))
                && f.get("focus") == Some(&self.focus)
                && number(&f, "results")? == (self.results - evicted) as u64
                && number(&f, "details")? == u64::from(self.focus == "CloseDetails")
                && number(&f, "button_releases")? == self.clicks
                && number(&f, "entries")? == u64::from(listed)
                && number(&f, "list_ok")? == u64::from(listed)
                && number(&f, "list_generation")? == u64::from(failed)
                && number(&f, "change")? == if failed { 3 } else { 0 }
                && f.get("update") == Some(&if failed { "failed" } else { "idle" })
                && f.get("power") == Some(&"running")
                && number(&f, "pending")? == 0
                && number(&f, "left")? == 0
                && number(&f, "resets")? == 0
                && number(&f, "evicted")? == evicted as u64,
        )
    }
}

pub(super) fn checkpoints(case: Case) -> impl Iterator<Item = Checkpoint> {
    let mut clicks = 0;
    std::iter::once(Checkpoint {
        case,
        name: "workbench-initial",
        focus: "Input",
        results: 0,
        clicks,
    })
    .chain(case.steps().iter().filter_map(move |&step| match step {
        Step::Click(..) => {
            clicks += 1;
            None
        }
        Step::Check(name, focus, results) => Some(Checkpoint {
            case,
            name,
            focus,
            results,
            clicks,
        }),
        _ => None,
    }))
}

pub(super) fn host_frames(case: Case, log: &str, bytes: u64) -> Result<usize> {
    let frame = format!("{}FRAME ", case.prefix());
    let ink = format!("{}INK ", case.prefix());
    let mut frames = log.lines().filter(|s| s.starts_with(&frame));
    let mut masks = log.lines().filter_map(|s| s.strip_prefix(&ink));
    let mut glyphs = 0;
    for cp in checkpoints(case) {
        let line = frames
            .next()
            .ok_or_else(|| bad("A2 rejection missing host frame"))?;
        if fields(line)?.get("name") != Some(&cp.name) || !cp.matches(line)? {
            return Err(bad(format!("A2 rejection host checkpoint {}", cp.name)));
        }
        if !case.probes(cp.name).is_empty() {
            let mut words = masks
                .next()
                .ok_or_else(|| bad("A2 rejection missing host masks"))?
                .split_whitespace();
            if words.next() != Some(cp.name) {
                return Err(bad("A2 rejection host mask order"));
            }
            let hashes = words
                .map(|w| u64::from_str_radix(w, 16).map_err(|_| bad("A2 rejection malformed mask")))
                .collect::<Result<Vec<_>>>()?;
            pixels::check(case, cp.name, bytes, &hashes)?;
            glyphs += hashes.len();
        }
    }
    if frames.next().is_some() || masks.next().is_some() {
        return Err(bad("A2 rejection extra host frame or masks"));
    }
    Ok(glyphs)
}

pub(super) fn host_log(c: &Context, r: &mut Runner, case: Case) -> Result<String> {
    let (test, file) = match case {
        Case::Capacity => ("capacity", "a2-capacity-host.log"),
        Case::FileSync => ("file_sync", "a2-filesync-host.log"),
        Case::ReadOnly => ("readonly", "a2-readonly-host.log"),
        Case::NoVolume => ("startup::no_volume", "a2-no-volume-host.log"),
        Case::MountFailure => ("startup::mount", "a2-mount-failure-host.log"),
    };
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
            &format!("workbench::tests::diagnostic::{test}::scenario_trace"),
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ]),
    )?;
    let path = r.dir.join(file);
    fs::write(&path, &log)?;
    crate::digest(&path, r)?;
    let prefix = format!("{}BOOT ", case.prefix());
    let boots = log
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix))
        .collect::<Vec<_>>();
    let [boot] = boots.as_slice() else {
        return Err(bad("A2 rejection missing or duplicate host scenario"));
    };
    if *boot != HOST_BOOT {
        return Err(bad("A2 rejection host identity"));
    }
    Ok(log)
}

impl Session {
    pub(super) fn rejection_steps(&mut self, case: Case, frame: &str) -> Result<()> {
        let mut checks = checkpoints(case).peekable();
        if !checks.next().unwrap().matches(frame)? {
            return Err(bad("A2 rejection unexpected initial state"));
        }
        for &step in case.steps() {
            match step {
                Step::Click(x, y) => self.click(x.into(), y.into())?,
                Step::Park => self.move_pointer(750, 68)?,
                Step::Type(text) => self.type_text(text)?,
                Step::Enter => self.tap("ret")?,
                Step::EnterLarge => {
                    let cp = checks
                        .peek()
                        .ok_or_else(|| bad("missing large reply checkpoint"))?;
                    let releases = number(&fields(&self.state()?)?, "releases")?;
                    // 来宾可能在两次事件之间同步输出全部记录。先送齐按下和释放，再核对新帧。
                    self.send(Value::Array(vec![
                        key_event("ret", true),
                        key_event("ret", false),
                    ]))?;
                    self.wait_until(self.deadline, |s| {
                        Ok(number(&fields(s)?, "releases")? == releases + 1 && cp.matches(s)?)
                    })?;
                }
                Step::Escape => self.tap("esc")?,
                Step::OperationId(seq) => {
                    let boot = u128::from_be_bytes(boot_id(&read_serial(&self.serial)?)?);
                    self.type_text(&format!("{boot:032x}:{seq}"))?;
                }
                Step::FillResults => {
                    for count in capacity::PAD {
                        self.command("pwd", count)?;
                    }
                }
                Step::ExplainFirst => {
                    let output = read_serial(&self.serial)?;
                    let replies = json_lines(&output, "RR:T10:REPLY ")?;
                    let id = replies
                        .first()
                        .and_then(|r| r["operation_id"].as_str())
                        .ok_or_else(|| bad("A2 rejection missing export ID"))?;
                    if id != format!("{:032x}:3", u128::from_be_bytes(boot_id(&output)?)) {
                        return Err(bad("A2 rejection foreign export ID"));
                    }
                    self.type_text(&format!("explain {id}"))?;
                }
                Step::ExplainStartup => {
                    let output = read_serial(&self.serial)?;
                    let id = super::diagnostic_startup::first_id(case, &output)?;
                    self.type_text(&format!("explain {id}"))?;
                }
                Step::Check(..) => {
                    let cp = checks.next().unwrap();
                    self.wait(|s| cp.matches(s))
                        .map_err(|e| bad(format!("A2 rejection {}: {e}", cp.name)))?;
                    self.snapshot(cp.name)?;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn snapshots(case: Case, snapshots: &[Snapshot]) -> Result<()> {
    if snapshots.len() != checkpoints(case).count() {
        return Err(bad("A2 rejection snapshot count"));
    }
    let mut previous = 0;
    for (cp, shot) in checkpoints(case).zip(snapshots) {
        let generation = number(&fields(&shot.frame)?, "generation")?;
        if shot.name != cp.name || !cp.matches(&shot.frame)? || generation <= previous {
            return Err(bad(format!("A2 rejection guest checkpoint {}", cp.name)));
        }
        previous = generation;
    }
    Ok(())
}

pub(super) fn guest_pixels(case: Case, image: &Ppm, name: &str, bytes: u64) -> Result<()> {
    pixels::guest(case, image, name, bytes)
}

pub(super) fn read_rows(log: &str, prefix: &str, details: &[usize]) -> Result<Vec<Value>> {
    let reply = format!("{prefix}REPLY ");
    let detail = format!("{prefix}DETAIL ");
    let mut rows = Vec::new();
    for line in log.lines() {
        let (is_detail, text) = if let Some(text) = line.strip_prefix(&reply) {
            (false, text)
        } else if let Some(text) = line.strip_prefix(&detail) {
            (true, text)
        } else {
            continue;
        };
        if is_detail != details.contains(&rows.len()) {
            return Err(bad("A2 rejection unexpected detail or command order"));
        }
        rows.push(serde_json::from_str(text).map_err(|e| bad(format!("A2 rejection reply: {e}")))?);
    }
    Ok(rows)
}

// 同一个 InputInvalid 帧无法区分空白、冒号和越卷。按实际消费顺序核对字符及提交、退出和点击。
pub(super) fn expected_input(case: Case, boot: &str) -> Vec<String> {
    let mut events = vec![];
    let text = |s: &str| {
        s.chars()
            .map(|ch| format!("text {}", ch as u32))
            .collect::<Vec<_>>()
    };
    for &step in case.steps() {
        match step {
            Step::Click(..) => events.extend(["button 1".into(), "button 0".into()]),
            Step::Enter | Step::EnterLarge => events.push("key enter 0 0".into()),
            Step::Escape => events.push("key escape 0 0".into()),
            Step::Type(s) => events.extend(text(s)),
            Step::ExplainFirst => events.extend(text(&format!("explain {boot}:3"))),
            Step::ExplainStartup => events.extend(text(&format!("explain {boot}:1"))),
            Step::OperationId(seq) => events.extend(text(&format!("{boot}:{seq}"))),
            Step::FillResults => {
                for _ in capacity::PAD {
                    events.extend(text("pwd"));
                    events.push("key enter 0 0".into());
                }
            }
            Step::Park | Step::Check(..) => (),
        }
    }
    if matches!(case, Case::ReadOnly | Case::Capacity) {
        events.extend(text("shutdown"));
        events.push("key enter 0 0".into());
    }
    events
}

pub(super) fn input(case: Case, output: &str, boot: &str) -> Result<()> {
    let events = output
        .lines()
        .filter_map(|l| l.strip_prefix("RR:T10:STEP "))
        .filter(|s| {
            s.starts_with("text ")
                || s.starts_with("button ")
                || s.starts_with("key enter 0 ")
                || s.starts_with("key escape 0 ")
        });
    if !events.eq(expected_input(case, boot)) {
        return Err(bad("A2 rejection consumed input differs from the scenario"));
    }
    Ok(())
}
