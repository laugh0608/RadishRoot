//! 真实键鼠驱动工作台，宿主用实际输入记录和同一只读盘重放；独立像素另行核对。
pub(super) mod at06;
pub(super) mod at07;
pub(super) mod at08;
pub(super) mod at17;
pub(super) mod at18;
pub(super) mod at21;
mod cases;
pub(super) mod copy_progress;
mod demo;
pub(super) mod device_timeout;
pub(super) mod diagnostic_capacity;
pub(super) mod diagnostic_export;
pub(super) mod diagnostic_failure;
pub(super) mod diagnostic_readonly;
mod diagnostic_rejection;
pub(super) mod diagnostic_startup;
pub(super) mod history;
mod link;
pub(super) mod measurement;
mod power;
pub(super) mod previews;
pub(super) mod queries;
pub(super) mod recovery;
pub(super) mod storage_faults;
pub(super) mod system_status;
pub(super) mod transfers;
pub(super) mod write_failures;
use crate::{
    error::{Error, Result},
    process::{self, Runner},
    qmp::Client,
    screen::{Ppm, Snapshot},
    vm::{fields, number},
    vm_graphics::read_serial,
};
pub use cases::execute;
pub use demo::execute as execute_demo;
pub(super) use demo::{DemoBoot, DemoMode};
pub use link::execute as execute_link;
pub use power::CASES as POWER_CASES;
pub(super) use power::READ_ONLY as READ_ONLY_POWER;
pub use power::execute as execute_power;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
fn bad(s: impl Into<String>) -> Error {
    Error::new("workbench-contract", s)
}
fn json_lines(output: &str, prefix: &str) -> Result<Vec<Value>> {
    output
        .lines()
        .filter_map(|line| line.strip_prefix(prefix))
        .map(|line| serde_json::from_str(line).map_err(|e| bad(e.to_string())))
        .collect()
}
fn boot_id(output: &str) -> Result<[u8; 16]> {
    let startup = output
        .lines()
        .find(|line| line.starts_with("RR:CONSOLE:READY "))
        .ok_or_else(|| bad("missing console startup"))?;
    let facts = fields(startup)?;
    u128::from_str_radix(
        facts
            .get("boot_id")
            .ok_or_else(|| bad("missing boot identity"))?,
        16,
    )
    .map(u128::to_be_bytes)
    .map_err(|_| bad("invalid boot identity"))
}

fn last_frame(serial: &str) -> Option<&str> {
    serial
        .split_inclusive('\n')
        .rfind(|line| line.ends_with('\n') && line.starts_with("RR:T10:FRAME "))
        .map(str::trim_end)
}
fn key_event(key: &str, down: bool) -> Value {
    json!({"type":"key","data":{"down":down,"key":{"type":"qcode","data":key}}})
}
pub struct Session {
    serial: PathBuf,
    frame_offset: u64,
    frame: String,
    socket: PathBuf,
    directory: PathBuf,
    client: Option<Client>,
    full: bool,
    gui: bool,
    mode: String,
    console_socket: Option<PathBuf>,
    deadline: Instant,
    initial: bool,
    power_done: bool,
    manual_prefill_bytes: usize,
    pub(super) demo: Option<DemoBoot>,
    pub(super) recovery: Option<recovery::Boot>,
    pub snapshots: Vec<Snapshot>,
}
impl Session {
    pub fn new(
        serial: &Path,
        socket: &Path,
        directory: &Path,
        full: bool,
        gui: bool,
        mode: &str,
        console_socket: Option<&Path>,
    ) -> Self {
        Self {
            serial: serial.into(),
            frame_offset: 0,
            frame: String::new(),
            socket: socket.into(),
            directory: directory.into(),
            client: None,
            full,
            gui,
            mode: mode.into(),
            console_socket: console_socket.map(PathBuf::from),
            deadline: Instant::now() + Duration::from_secs(if gui { 600 } else { 60 }),
            initial: false,
            power_done: false,
            manual_prefill_bytes: 0,
            demo: None,
            recovery: None,
            snapshots: vec![],
        }
    }
    fn state(&mut self) -> Result<String> {
        Ok(self.read_frame()?.0)
    }
    fn read_frame(&mut self) -> Result<(String, bool)> {
        let fresh = crate::vm_graphics::read_serial_from(&self.serial, self.frame_offset)?;
        if fresh.contains(":FAIL ") {
            return Err(bad("guest failure during workbench input"));
        }
        self.frame_offset += fresh.len() as u64;
        if let Some(frame) = last_frame(&fresh) {
            self.frame = frame.to_owned();
        }
        if self.frame.is_empty() {
            return Err(bad("no workbench frame"));
        }
        Ok((
            self.frame.clone(),
            fresh
                .lines()
                .any(|line| line.starts_with("RR:T11:ITEM query=")),
        ))
    }
    fn wait(&mut self, predicate: impl Fn(&str) -> Result<bool>) -> Result<String> {
        let deadline = (Instant::now() + Duration::from_secs(3)).min(self.deadline);
        self.wait_until(deadline, predicate)
    }
    fn wait_until(
        &mut self,
        deadline: Instant,
        predicate: impl Fn(&str) -> Result<bool>,
    ) -> Result<String> {
        loop {
            let state = self.state()?;
            if predicate(&state)? {
                return Ok(state);
            }
            if Instant::now() >= deadline {
                return Err(bad("workbench input deadline"));
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn wait_for_focus(&mut self, focus: &str) -> Result<()> {
        self.wait(|state| Ok(fields(state)?.get("focus") == Some(&focus)))?;
        Ok(())
    }
    fn wait_for_file_count(&mut self, entries: u64) -> Result<()> {
        self.wait(|state| {
            let frame = fields(state)?;
            Ok(number(&frame, "pending")? == 0
                && number(&frame, "list_ok")? == 1
                && number(&frame, "entries")? == entries)
        })?;
        Ok(())
    }
    fn snapshot_file_details(&mut self, name: &str) -> Result<()> {
        self.click(27, 687)?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot(name)?;
        self.tap("esc")
    }
    fn send(&mut self, events: serde_json::Value) -> Result<()> {
        self.client
            .as_mut()
            .ok_or_else(|| bad("missing QMP"))?
            .execute("input-send-event", json!({"events":events}))?;
        Ok(())
    }
    fn key(&mut self, key: &str, down: bool) -> Result<()> {
        let before = self.state()?;
        let before = fields(&before)?;
        let counter = if down { "events" } else { "releases" };
        let n = number(&before, counter)?;
        self.send(Value::Array(vec![key_event(key, down)]))?;
        self.wait(|s| Ok(number(&fields(s)?, counter)? > n))?;
        Ok(())
    }
    fn tap(&mut self, key: &str) -> Result<()> {
        self.key(key, true)?;
        self.key(key, false)
    }
    fn repeat_text_key(&mut self, key: &str, mut count: usize) -> Result<()> {
        if count == 0 {
            return Ok(());
        }
        // 保持同一个实体键按下。每批最多八个 make，产生至多一轮的十六个 Key/Text 事件。
        let before = self.state()?;
        let before = fields(&before)?;
        let releases = number(&before, "releases")?;
        let mut events = number(&before, "events")?;
        while count > 0 {
            let batch = count.min(8);
            events += 2 * batch as u64;
            self.send(Value::Array(
                (0..batch).map(|_| key_event(key, true)).collect(),
            ))?;
            self.wait(|state| {
                let f = fields(state)?;
                if number(&f, "resets")? != 0
                    || number(&f, "events")? > events
                    || number(&f, "releases")? != releases
                {
                    return Err(bad("unexpected keyboard repeat events"));
                }
                Ok(number(&f, "events")? == events)
            })?;
            count -= batch;
        }
        self.key(key, false)
    }
    fn type_text(&mut self, line: &str) -> Result<()> {
        for c in line.chars() {
            let s = c.to_ascii_lowercase().to_string();
            let key = match c {
                ' ' => "spc",
                '.' | '>' => "dot",
                ',' | '<' => "comma",
                '-' | '_' => "minus",
                '/' => "slash",
                '\'' | '"' => "apostrophe",
                ':' => "semicolon",
                '\\' | '|' => "backslash",
                '=' => "equal",
                _ => s.as_str(),
            };
            let shifted = c.is_ascii_uppercase() || matches!(c, '"' | ':' | '|' | '<' | '>' | '_');
            if shifted {
                self.key("shift", true)?;
            }
            self.tap(key)?;
            if shifted {
                self.key("shift", false)?;
            }
        }
        Ok(())
    }
    fn console_input(&self, input: Vec<u8>) -> Result<()> {
        self.console_input_batched(input, 1)
    }
    fn console_input_batched(&self, input: Vec<u8>, batch: usize) -> Result<()> {
        self.console_input_batched_after(input, batch, 0)
    }
    fn console_input_batched_after(
        &self,
        input: Vec<u8>,
        batch: usize,
        first_seq: usize,
    ) -> Result<()> {
        let socket = self
            .console_socket
            .as_ref()
            .ok_or_else(|| bad("external console socket missing"))?;
        let mut console = crate::vm_shell::Session::for_input(
            socket,
            &self.serial,
            &self.directory,
            input,
            first_seq,
            batch,
        )?;
        while !console.poll()? {
            if Instant::now() >= self.deadline {
                return Err(bad("external input case deadline"));
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }
    fn command(&mut self, line: &str, count: u64) -> Result<()> {
        self.type_text(line)?;
        self.tap("ret")?;
        self.wait(|s| {
            let f = fields(s)?;
            Ok(number(&f, "results")? == count && number(&f, "pending")? == 0)
        })?;
        Ok(())
    }
    fn click(&mut self, x: u64, y: u64) -> Result<()> {
        self.move_pointer(x, y)?;
        self.left_button(true)?;
        self.left_button(false)
    }
    fn move_pointer(&mut self, x: u64, y: u64) -> Result<()> {
        loop {
            let s = self.state()?;
            let f = fields(&s)?;
            let (sx, sy) = (number(&f, "x")?, number(&f, "y")?);
            if (sx, sy) == (x, y) {
                break;
            }
            let dx = (x as i64 - sx as i64).clamp(-100, 100);
            let dy = (y as i64 - sy as i64).clamp(-100, 100);
            self.send(json!([{"type":"rel","data":{"axis":"x","value":dx}},{"type":"rel","data":{"axis":"y","value":dy}}]))?;
            self.wait(|s| {
                let f = fields(s)?;
                Ok(number(&f, "x")? == (sx as i64 + dx) as u64
                    && number(&f, "y")? == (sy as i64 + dy) as u64)
            })?;
        }
        Ok(())
    }
    fn left_button(&mut self, down: bool) -> Result<()> {
        self.send(json!([{"type":"btn","data":{"button":"left","down":down}}]))?;
        self.wait(|s| Ok(number(&fields(s)?, "left")? == u64::from(down)))?;
        Ok(())
    }
    fn snapshot(&mut self, name: &str) -> Result<()> {
        let serial = read_serial(&self.serial)?;
        let frame = last_frame(&serial).ok_or_else(|| bad("no workbench frame"))?;
        self.snapshot_at(name, &serial, frame)
    }
    fn snapshot_at(&mut self, name: &str, serial: &str, frame: &str) -> Result<()> {
        let path = self.directory.join(format!("{name}.ppm"));
        if path.exists() {
            return Err(bad("screenshot exists"));
        }
        // 保留本帧前实际消费的输入 / 服务步骤，宿主只重放此记录。
        let mut replay = String::new();
        for line in serial.lines() {
            if let Some(step) = line.strip_prefix("RR:T10:STEP ") {
                replay.push_str(step);
                replay.push('\n');
            }
            if line == frame {
                break;
            }
        }
        fs::write(self.directory.join(format!("{name}.steps")), replay)?;
        self.client
            .as_mut()
            .ok_or_else(|| bad("missing QMP"))?
            .execute("screendump", json!({"filename":path,"format":"ppm"}))?;
        self.snapshots.push(Snapshot {
            name: name.into(),
            frame: frame.into(),
            path,
        });
        Ok(())
    }
    pub fn poll(&mut self) -> Result<bool> {
        // 人工演示由进程监视器统一计时，超时保留 124 及进程回收证据。
        if !(self.gui && self.demo.is_some()) && Instant::now() >= self.deadline {
            return Err(bad("workbench case deadline"));
        }
        let serial = read_serial(&self.serial)?;
        if serial.contains(":FAIL ") && serial.ends_with('\n') {
            return Err(bad("guest failure before workbench ready"));
        }
        if self.client.is_none() && self.socket.exists() {
            self.client = Some(Client::connect(
                &self.socket,
                &self.directory.join("qmp.jsonl"),
            )?);
        }
        if !serial.contains("RR:T10:READY ") || self.client.is_none() {
            return Ok(false);
        }
        let Some(state) = last_frame(&serial) else {
            return Ok(false);
        };
        if number(&fields(state)?, "pending")? != 0 {
            return Ok(false);
        }
        if !self.initial {
            self.snapshot_at("workbench-initial", &serial, state)?;
            self.initial = true;
            if self.gui
                && let Some(demo) = &self.demo
            {
                demo::manual::prompt(demo);
            }
        }
        if self.demo.is_some() {
            return self.demo_poll(&serial, state);
        }
        if let Some(recovery) = self.recovery {
            return self.recovery_poll(recovery);
        }
        if at08::is_directory_case(&self.mode) {
            return self.directory_poll(state);
        }
        if history::is_case(&self.mode) {
            return self.history_poll(state);
        }
        if self.mode == previews::MODE {
            return self.preview_poll(state);
        }
        if self.mode == queries::MODE {
            return self.query_poll(state);
        }
        if self.mode == diagnostic_export::MODE {
            return self.diagnostic_export_poll(state);
        }
        if self.mode == diagnostic_failure::MODE {
            return self.diagnostic_failure_poll(state);
        }
        if self.mode == diagnostic_readonly::MODE {
            return self.diagnostic_readonly_poll(state);
        }
        if diagnostic_startup::is_case(&self.mode) {
            return self.diagnostic_startup_poll(state);
        }
        if self.mode == diagnostic_capacity::MODE {
            return self.diagnostic_capacity_poll(state);
        }
        if system_status::is_case(&self.mode) {
            return self.system_status_poll(state);
        }
        if storage_faults::is_case(&self.mode) {
            return self.storage_fault_poll();
        }
        if write_failures::is_case(&self.mode) {
            return self.write_failure_poll();
        }
        if device_timeout::is_case(&self.mode) {
            return self.device_timeout_poll();
        }
        if at21::is_case(&self.mode) {
            return self.power_cycle_poll(&serial);
        }
        if self.mode == at17::MODE {
            return self.resource_cycles_poll();
        }
        if let Some(phase) = at18::Phase::from_mode(&self.mode) {
            return self.latency_poll(phase);
        }
        if self.mode == copy_progress::MODE {
            return self.copy_progress_poll();
        }
        if transfers::is_transfer_case(&self.mode) {
            return self.transfer_poll(state);
        }
        if self.mode.starts_with("t12-") {
            return self.power_poll();
        }
        if self.gui {
            let f = fields(state)?;
            if number(&f, "releases")? < 2
                || number(&f, "button_releases")? < 1
                || number(&f, "results")? < 1
            {
                return Ok(false);
            }
            self.snapshot("workbench-window")?;
        } else if self.mode.starts_with("t11-") {
            self.link_steps()?;
        } else if self.mode == at06::MODE {
            self.at06_steps()?;
        } else if self.mode == at07::MODE {
            self.at07_steps()?;
        } else if self.mode == measurement::MODE {
            self.measurement_steps()?;
        } else if !self.mode.is_empty() {
            self.case_steps()?;
        } else if self.full {
            self.command("help", 1)?;
            self.snapshot("workbench-help")?;
            self.command("notacommand", 2)?;
            self.snapshot("workbench-parse-error")?;
            self.command("write denied.txt x", 3)?;
            self.snapshot("workbench-readonly")?;
            self.click(590, 116)?;
            self.wait(|s| Ok(number(&fields(s)?, "details")? == 1))?;
            self.snapshot("workbench-details")?;
            self.tap("esc")?;
            self.tap("tab")?;
            self.tap("ret")?;
            self.snapshot("workbench-keyboard-focus")?;
        }
        let generation = number(&fields(&self.state()?)?, "generation")?;
        thread::sleep(Duration::from_millis(550));
        let serial = read_serial(&self.serial)?;
        let idle = serial
            .lines()
            .filter(|l| l.starts_with("RR:T07:IDLE "))
            .rev()
            .take(2)
            .map(fields)
            .collect::<Result<Vec<_>>>()?;
        if idle.len() != 2
            || idle.iter().any(|f| {
                number(f, "generation").ok() != Some(generation)
                    || number(f, "pending").ok() != Some(0)
            })
        {
            return Err(bad("workbench did not become idle"));
        }
        Ok(true)
    }
}
fn independent(image: &Ppm, frame: &str, expected: (usize, usize)) -> Result<()> {
    let f = fields(frame)?;
    let (w, h) = (
        number(&f, "width")? as usize,
        number(&f, "height")? as usize,
    );
    let (x, y) = (number(&f, "x")? as usize, number(&f, "y")? as usize);
    if (w, h) != expected || image.width != w || image.height != h || x >= w || y >= h {
        return Err(bad("workbench screenshot geometry"));
    }
    let pixel = |x: usize, y: usize| &image.pixels[(y * w + x) * 3..(y * w + x) * 3 + 3];
    if pixel(x, y) != [32, 47, 42] || ((x, y) != (0, 0) && pixel(0, 0) != [239, 242, 239]) {
        return Err(bad("workbench pointer/background pixel"));
    }
    // 内建 10x20 R 的独立 BDF 行；工作台标题左上为 (12,8)。
    for (i, bit) in [0, 1, 1, 1, 1, 1, 1, 0, 0, 0].into_iter().enumerate() {
        if pixel(12 + i, 11)
            != if bit == 1 {
                [32, 47, 42]
            } else {
                [239, 242, 239]
            }
        {
            return Err(bad("workbench independent title glyph"));
        }
    }
    Ok(())
}
pub fn verify(
    runner: &mut Runner,
    host: &Path,
    directory: &Path,
    disk: &Path,
    boot: [u8; 16],
    mut session: Session,
    output: &str,
) -> Result<()> {
    let exit_reason = if session.demo.is_some()
        || session.recovery.is_some()
        || at08::is_directory_case(&session.mode)
        || history::is_case(&session.mode)
        || session.mode == previews::MODE
        || session.mode == queries::MODE
        || session.mode == diagnostic_export::MODE
        || session.mode == diagnostic_readonly::MODE
        || session.mode == diagnostic_capacity::MODE
        || at18::Phase::from_mode(&session.mode).is_some()
        || session.mode == at21::NORMAL
        || session.mode == at17::MODE
        || session.mode == copy_progress::MODE
        || session.mode == system_status::READ_ONLY
        || session.mode == storage_faults::PRIMARY
        || transfers::normal_shutdown(&session.mode)
    {
        Some("guest-shutdown")
    } else if session.mode.starts_with("t12-") && !power::failure(&session.mode) {
        Some(if session.mode == "t12-reboot" {
            "guest-reset"
        } else {
            "guest-shutdown"
        })
    } else {
        None
    };
    if let Some(reason) = exit_reason {
        session
            .client
            .as_mut()
            .ok_or_else(|| bad("missing QMP exit observer"))?
            .guest_exit(reason)?;
        runner.record("power_exit=natural qmp_guest_reason=verified")?;
    }
    let full = session.full && session.mode.is_empty();
    let input = match &session.demo {
        Some(DemoBoot::Reopen { .. }) if session.gui => InputEvidence::Keyboard,
        Some(_) => InputEvidence::KeyboardAndPointer,
        _ if matches!(session.recovery, Some(recovery::Boot::Reopen { .. })) => {
            InputEvidence::Keyboard
        }
        _ if session.mode == device_timeout::UNCONFIRMED => InputEvidence::Keyboard,
        _ if matches!(session.mode.as_str(), copy_progress::MODE | at17::MODE) => {
            InputEvidence::Keyboard
        }
        _ if storage_faults::is_case(&session.mode) && session.mode != storage_faults::BOTH => {
            InputEvidence::Keyboard
        }
        _ if full
            || session.gui
            || session.recovery.is_some()
            || session.mode == history::MODE
            || session.mode == previews::MODE
            || session.mode == queries::MODE
            || session.mode == diagnostic_export::MODE
            || session.mode == diagnostic_failure::MODE
            || session.mode == diagnostic_readonly::MODE
            || diagnostic_startup::is_case(&session.mode)
            || session.mode == diagnostic_capacity::MODE
            || system_status::is_case(&session.mode)
            || session.mode == storage_faults::BOTH
            || write_failures::is_case(&session.mode)
            || session.mode == device_timeout::TIMEOUT
            || session.mode == at07::MODE
            || at08::is_directory_case(&session.mode) =>
        {
            InputEvidence::KeyboardAndPointer
        }
        _ if session.mode == history::RECOVERY => InputEvidence::Keyboard,
        _ if transfers::is_transfer_case(&session.mode) => InputEvidence::KeyboardAndPointer,
        _ if session.mode == measurement::MODE
            || at18::Phase::from_mode(&session.mode).is_some() =>
        {
            InputEvidence::Keyboard
        }
        _ => InputEvidence::None,
    };
    validate(output, full, input)?;
    if let Some(demo) = &session.demo {
        if session.gui {
            demo::manual::verify(demo, directory, &session.snapshots)?;
        }
        demo::validate(output, demo, boot, session.gui, &session.snapshots)?;
    } else if let Some(recovery) = session.recovery {
        recovery::validate(output, boot, &session.snapshots, recovery)?;
    } else if session.mode.starts_with("t12-") {
        power::validate(output, &session.mode)?;
    } else if session.mode.starts_with("t11-") {
        link::validate(output, &session.mode)?;
    } else if session.mode == at06::MODE {
        at06::validate_input(output, boot, &session.snapshots)?;
    } else if session.mode == at07::MODE {
        at07::validate(output, &session.snapshots)?;
    } else if at08::is_directory_case(&session.mode) {
        at08::validate(output, &session.mode, boot, &session.snapshots)?;
    } else if history::is_case(&session.mode) {
        history::validate(output, boot, &session.snapshots, &session.mode)?;
    } else if session.mode == previews::MODE {
        previews::validate(output, boot, &session.snapshots)?;
    } else if session.mode == queries::MODE {
        queries::validate(directory, output, boot, &session.snapshots)?;
    } else if session.mode == diagnostic_export::MODE {
        diagnostic_export::validate_guest(output, boot, &session.snapshots)?;
    } else if session.mode == diagnostic_failure::MODE {
        diagnostic_failure::validate_guest(output, boot, &session.snapshots)?;
    } else if session.mode == diagnostic_readonly::MODE {
        diagnostic_readonly::validate_guest(output, boot, &session.snapshots)?;
    } else if diagnostic_startup::is_case(&session.mode) {
        diagnostic_startup::validate_guest(output, boot, &session.snapshots, &session.mode)?;
    } else if session.mode == diagnostic_capacity::MODE {
        diagnostic_capacity::validate_guest(output, boot, &session.snapshots)?;
    } else if system_status::is_case(&session.mode) {
        system_status::validate(output, boot, &session.snapshots, &session.mode)?;
    } else if storage_faults::is_case(&session.mode) {
        storage_faults::validate(output, boot, &session.snapshots, &session.mode)?;
    } else if write_failures::is_case(&session.mode) {
        write_failures::validate(output, boot, &session.snapshots, &session.mode)?;
    } else if device_timeout::is_case(&session.mode) {
        device_timeout::validate(output, boot, &session.snapshots, &session.mode)?;
    } else if session.mode == copy_progress::MODE {
        copy_progress::validate(output, boot, &session.snapshots)?;
    } else if transfers::is_transfer_case(&session.mode) {
        transfers::validate(output, &session.mode, boot, &session.snapshots)?;
    } else if at21::is_case(&session.mode) {
        at21::validate(output, boot, &session.mode)?;
    } else if session.mode == at17::MODE {
        at17::validate(directory, output, boot)?;
    } else if let Some(phase) = at18::Phase::from_mode(&session.mode) {
        at18::validate(output, boot, &session.snapshots, phase)?;
    } else if session.mode == measurement::MODE {
        measurement::verify_frames(&session.snapshots)?;
    } else if !session.mode.is_empty() {
        cases::validate(output, &session.mode)?;
    }
    if output
        .lines()
        .filter(|l| l.starts_with("RR:T10:READY "))
        .count()
        != 1
        || output.contains("RR:T07:FRAME ")
    {
        return Err(bad("workbench ready identity"));
    }
    let mut report = vec![];
    let comparison_scope = if session.mode == diagnostic_capacity::MODE {
        "independent pixels only because workbench steps omit the UART preload"
    } else {
        "readonly source only; writable cases have independent DATA verification"
    };
    let geometry = if history::is_case(&session.mode) {
        (1440, 900)
    } else {
        (1024, 768)
    };
    for snapshot in session.snapshots {
        let image = Ppm::read(&snapshot.path)?;
        independent(&image, &snapshot.frame, geometry)?;
        let compare_host = session.demo.is_none()
            && (matches!(
                session.mode.as_str(),
                "" | "t10-pages"
                    | at07::MODE
                    | measurement::MODE
                    | previews::MODE
                    | queries::MODE
                    | diagnostic_readonly::MODE
            ) || system_status::replayable(&session.mode, &snapshot.name));
        if session.mode == at07::MODE {
            at07::pixels(&image, &snapshot.name)?;
        }
        if session.mode == diagnostic_export::MODE {
            diagnostic_export::pixels(&image, &snapshot.name)?;
        }
        if session.mode == diagnostic_failure::MODE {
            diagnostic_failure::pixels(&image, &snapshot.name, output)?;
        }
        if session.mode == diagnostic_readonly::MODE {
            diagnostic_readonly::pixels(&image, &snapshot.name)?;
        }
        if diagnostic_startup::is_case(&session.mode) {
            diagnostic_startup::pixels(&image, &snapshot.name, &session.mode)?;
        }
        if session.mode == diagnostic_capacity::MODE {
            diagnostic_capacity::pixels(&image, &snapshot.name)?;
        }
        if at08::is_directory_case(&session.mode) {
            at08::pixels(&image, &snapshot.name)?;
        }
        if transfers::is_transfer_case(&session.mode) {
            transfers::pixels(&image, &snapshot.name)?;
        }
        if compare_host {
            let dir = process::unique_directory(directory, "workbench-host")?;
            runner.run(
                Command::new(host)
                    .arg(&dir)
                    .arg("--workbench-disk")
                    .arg(disk)
                    .arg("--boot-id")
                    .arg(format!("{:032x}", u128::from_be_bytes(boot)))
                    .arg("--replay")
                    .arg(directory.join(format!("{}.steps", snapshot.name))),
            )?;
            let shared = Ppm::read(&dir.join("frame.ppm"))?;
            if image.width != shared.width
                || image.height != shared.height
                || image.pixels != shared.pixels
            {
                return Err(bad(format!(
                    "host/guest workbench mismatch: {}",
                    snapshot.name
                )));
            }
        }
        let mut damaged = Ppm {
            width: image.width,
            height: image.height,
            pixels: image.pixels.clone(),
        };
        let f = fields(&snapshot.frame)?;
        let x = number(&f, "x")? as usize;
        let y = number(&f, "y")? as usize;
        damaged.pixels[(y * image.width + x) * 3] ^= 1;
        if independent(&damaged, &snapshot.frame, geometry).is_ok() {
            return Err(bad("damaged workbench screenshot accepted"));
        }
        crate::digest(&snapshot.path, runner)?;
        report.push(json!({"name":snapshot.name,"frame":snapshot.frame,"independent_pixels":true,"host_same_view":compare_host,"host_comparison_scope":comparison_scope,"damaged_pixel_rejected":true}));
    }
    fs::write(
        directory.join("workbench-screen-report.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| bad(e.to_string()))?,
    )?;
    Ok(())
}

enum InputEvidence {
    None,
    Keyboard,
    KeyboardAndPointer,
}

fn validate(output: &str, full: bool, input: InputEvidence) -> Result<()> {
    let frames = output
        .lines()
        .filter(|l| l.starts_with("RR:T10:FRAME "))
        .map(fields)
        .collect::<Result<Vec<_>>>()?;
    if frames.len() < 2 {
        return Err(bad("missing workbench initial / ready frames"));
    }
    let mut events = 0;
    let mut releases = 0;
    for (i, f) in frames.iter().enumerate() {
        if number(f, "generation")? != i as u64 + 1
            || number(f, "events")? < events
            || number(f, "releases")? < releases
            || number(f, "heap")? > 1024 * 1024
            || number(f, "entries")? > 200
            || number(f, "results")? > 16
        {
            return Err(bad("workbench frame sequence / budget"));
        }
        events = number(f, "events")?;
        releases = number(f, "releases")?;
    }
    let replies = output
        .lines()
        .filter_map(|l| l.strip_prefix("RR:T10:REPLY "))
        .map(|s| serde_json::from_str::<serde_json::Value>(s).map_err(|e| bad(e.to_string())))
        .collect::<Result<Vec<_>>>()?;
    if full {
        if replies.len() != 3
            || replies[0]["ok"] != true
            || replies[0]["output"]["kind"] != "help"
            || replies[1]["ok"] != false
            || replies[1]["error"]["kind"] != "parse"
            || replies[1]["error"]["code"] != "UnknownCommand"
            || !replies[1]["operation_id"].is_null()
            || replies[2]["ok"] != false
            || replies[2]["error"]["detail"]["code"] != "ReadOnly"
            || replies[2]["error"]["detail"]["stage"] != "Validate"
            || replies[2]["error"]["detail"]["object"] != "/data/denied.txt"
            || replies[2]["error"]["detail"]["partial_effect"]["may_have_changed"] != false
        {
            return Err(bad(
                "graphical command result differs from independent expected facts",
            ));
        }
        let details = output
            .lines()
            .filter_map(|l| l.strip_prefix("RR:T10:DETAIL "))
            .map(|s| serde_json::from_str::<serde_json::Value>(s).map_err(|e| bad(e.to_string())))
            .collect::<Result<Vec<_>>>()?;
        if details.len() != 1
            || details[0]["ok"] != true
            || details[0]["output"]["record"]["operation_id"] != replies[2]["operation_id"]
            || details[0]["output"]["record"]["status"] != "Failed"
            || details[0]["output"]["record"]["error"]["code"] != "ReadOnly"
        {
            return Err(bad(
                "graphical failure detail did not retain operation identity / facts",
            ));
        }
    }
    if !matches!(input, InputEvidence::None) && releases < 2 {
        return Err(bad("missing actual keyboard release"));
    }
    if matches!(input, InputEvidence::KeyboardAndPointer)
        && number(frames.last().unwrap(), "button_releases")? < 1
    {
        return Err(bad("missing actual pointer release"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_progress_counts_only_new_complete_item_lines() {
        use std::io::Write;
        let dir = process::unique_directory(
            &std::env::temp_dir().canonicalize().unwrap(),
            "rr-locate-test",
        )
        .unwrap();
        let log = dir.join("serial.log");
        let mut f = fs::File::create_new(&log).unwrap();
        let mut session = Session::new(&log, &dir, &dir, false, false, "", None);
        write!(
            f,
            "RR:T10:FRAME generation=1 pending=1\nRR:T11:PAGE query=6\nRR:T11:ITEM query=6 name=70"
        )
        .unwrap();
        assert!(!session.read_frame().unwrap().1);
        writeln!(f, "30").unwrap();
        let (frame, progress) = session.read_frame().unwrap();
        assert!(progress);
        assert!(frame.ends_with("pending=1"));
        assert!(!session.read_frame().unwrap().1);
        writeln!(f, "RR:T10:FRAME generation=2 pending=0").unwrap();
        let (frame, progress) = session.read_frame().unwrap();
        assert!(!progress);
        assert!(frame.ends_with("pending=0"));
        drop(f);
        fs::remove_file(log).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn keyboard_only_reopen_requires_keys_while_pointer_check_stays_strict() {
        let initial = "RR:T10:FRAME generation=1 events=0 releases=0 button_releases=0 heap=0 entries=0 results=0";
        let keyboard = "RR:T10:FRAME generation=2 events=4 releases=2 button_releases=0 heap=0 entries=1 results=1";
        let no_input = "RR:T10:FRAME generation=2 events=0 releases=0 button_releases=0 heap=0 entries=1 results=0";
        let output = format!("{initial}\n{keyboard}\n");
        validate(&output, false, InputEvidence::Keyboard).unwrap();
        assert_eq!(
            validate(&output, false, InputEvidence::KeyboardAndPointer)
                .unwrap_err()
                .detail,
            "missing actual pointer release"
        );
        assert_eq!(
            validate(
                &format!("{initial}\n{no_input}\n"),
                false,
                InputEvidence::Keyboard
            )
            .unwrap_err()
            .detail,
            "missing actual keyboard release"
        );
    }
}
