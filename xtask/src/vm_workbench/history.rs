//! T17 从真实 QMP 键鼠和 COM1 输入，两个会话一直存活至正常关机。
mod verify;
use super::{Session, bad, fields, json_lines, key_event, number};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_shell, vm_storage,
};
use serde_json::Value;
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};
pub(super) use verify::validate;

pub(crate) const MODE: &str = "t17-history";
pub(super) const RECOVERY: &str = "t17-recovery";
pub(crate) fn is_case(mode: &str) -> bool {
    matches!(mode, MODE | RECOVERY)
}
const WIDTH: usize = 4096;
fn files() -> Vec<Expected> {
    let mut entries = vec![Expected {
        id: "preview",
        path: "a.bin".into(),
        bytes: vec![0; 65536],
    }];
    for i in 1..=200 {
        entries.push(Expected {
            id: "page",
            path: format!("p{i:03}.txt"),
            bytes: vec![b'x'],
        });
    }
    entries
}
pub(crate) fn execute(
    c: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let disk = vm_storage::clone_sparse(source, runner)?;
    let check = |runner: &mut Runner, mode| {
        vm_fat::tools_with_files(
            c,
            runner,
            manifest,
            &disk,
            FatCheck {
                mode,
                files: files(),
                directories: vec![],
            },
        )
    };
    check(runner, "prepare")?;
    let before = vm_fat::sha(&disk, runner)?;
    for scenario in [MODE, RECOVERY] {
        vm::boot_workbench(runner, manifest, machine, source, &disk, true, scenario)?;
        if vm_fat::sha(&disk, runner)? != before {
            return Err(bad("T17 read-only DATA changed"));
        }
    }
    vm_fat::outside_unchanged(source, &disk, manifest)?;
    check(runner, "verify")?;
    runner.record("t17_history=pass full_sessions=2 independent_fat=201 unchanged_disk=true")?;
    println!("T17 guest sessions, history boundaries, scroll focus and live heap verified");
    Ok(())
}

fn serial_load() -> Vec<u8> {
    // 4095 字节加 é 跨到 4097。退回原历史后在末尾补一位，形成第一条满长行。
    let mut input = format!("u{}00\r\x10é\r\x100\r", "🍀".repeat(1023)).into_bytes();
    for i in 1..100 {
        input.extend_from_slice(format!("\x10\x08\x08{i:02}\r").as_bytes());
    }
    // 读回最后一条原文后取消草稿。结合前面各次回看独立核对全部满长输入。
    input.extend_from_slice(b"\x10\x03");
    input
}

impl Session {
    fn history_uart(&self, bytes: Vec<u8>, first: usize) -> Result<()> {
        let dir = crate::process::unique_directory(&self.directory, "uart")?;
        let socket = self
            .console_socket
            .as_ref()
            .ok_or_else(|| bad("T17 missing COM1 socket"))?;
        let mut input = vm_shell::Session::for_input(socket, &self.serial, &dir, bytes, first, 8)?;
        while !input.poll()? {
            if Instant::now() >= self.deadline {
                return Err(bad("T17 COM1 deadline"));
            }
            thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
    fn history_keys(&mut self, keys: &[&str]) -> Result<()> {
        let before = number(&fields(&self.state()?)?, "releases")?;
        let events = keys
            .iter()
            .flat_map(|k| [key_event(k, true), key_event(k, false)])
            .collect();
        self.send(Value::Array(events))?;
        self.wait(|s| {
            let f = fields(s)?;
            if number(&f, "resets")? != 0 || number(&f, "releases")? > before + keys.len() as u64 {
                return Err(bad("T17 unexpected key sequence"));
            }
            Ok(
                number(&f, "releases")? == before + keys.len() as u64
                    && number(&f, "pending")? == 0,
            )
        })?;
        Ok(())
    }
    pub(super) fn history_poll(&mut self, state: &str) -> Result<bool> {
        if fields(state)?.get("power") == Some(&"failed") {
            return Err(bad("T17 shutdown failed"));
        }
        if self.power_done {
            return Ok(false);
        }
        self.wait_for_file_count(200)?;
        if self.mode == RECOVERY {
            self.history_recovery()?;
            self.power_done = true;
            return Ok(false);
        }
        self.type_text("history")?;
        self.repeat_text_key("spc", WIDTH - 9)?;
        self.history_keys(&["0", "ret"])?; // 4095
        self.history_keys(&["up", "0", "ret"])?; // 4096，后两位为 00
        for i in 1..100 {
            let units = (i % 10).to_string();
            if i % 10 == 0 {
                self.history_keys(&["up", "backspace", "backspace"])?;
                self.history_keys(&[&(i / 10).to_string(), &units, "ret"])?;
            } else {
                self.history_keys(&["up", "backspace", &units, "ret"])?;
            }
        }
        self.click(32, 162)?;
        self.tap("ret")?;
        self.wait_for_focus("CloseDetails")?;
        self.click(620, 521)?;
        self.wait_for_focus("Input")?;
        let bytes = serial_load();
        self.history_uart(bytes, 0)?;
        self.snapshot("full-sessions")?;
        // 101 次满长提交。原来的数字后缀替换成空格，执行完整的 history。
        self.history_keys(&["up", "backspace", "backspace"])?;
        self.history_keys(&["spc", "spc", "ret"])?;
        self.snapshot("row-limit")?;
        self.type_text("pd")?;
        self.tap("left")?;
        self.tap("pgdn")?;
        self.wait_for_focus("Input")?;
        self.snapshot("page-down")?;
        self.tap("pgup")?;
        self.click(680, 494)?; // 输出 Down，详情仍打开
        self.wait_for_focus("Input")?;
        self.click(1400, 18)?;
        self.wait_for_focus("Input")?;
        // 两次翻页让第一条历史记录进入视口，便于与输入环淘汰后的旧快照比较。
        self.tap("pgup")?;
        self.tap("pgdn")?;
        self.tap("pgdn")?;
        self.snapshot("byte-limit")?;
        self.history_keys(&["w", "ret"])?; // 保留光标，pd 变成 pwd
        self.click(28, 112)?; // 上一个图形结果仍保有当时的快照
        self.click(35, 520)?;
        self.tap("pgdn")?;
        self.tap("pgdn")?;
        self.snapshot("retained-history")?;
        self.command("clear", 0)?;
        self.command("shutdown", 1)?;
        self.power_done = true;
        Ok(false)
    }
    fn history_recovery(&mut self) -> Result<()> {
        self.command("ls", 1)?;
        let log = crate::vm_graphics::read_serial(&self.serial)?;
        let list = json_lines(&log, "RR:T10:REPLY ")?
            .pop()
            .ok_or_else(|| bad("T17 graphical list"))?;
        let id = list["operation_id"]
            .as_str()
            .ok_or_else(|| bad("T17 graphical list identity"))?;
        self.command("clear", 0)?;
        self.command("clear", 0)?;
        self.command("ls --next", 1)?;
        self.command(&format!("explain {id}"), 2)?;
        // 串口查询自己的原操作。按第一次实际 ls 回复取得完整 ID。
        let mut input = serial_load();
        input.extend_from_slice(b"history\rls\rclear\rclear\rls --next\r");
        let sent = input.len();
        self.history_uart(input, 0)?;
        let log = crate::vm_graphics::read_serial(&self.serial)?;
        let replies = json_lines(&log, "RR:CONSOLE:REPLY ")?;
        let original = replies
            .get(102)
            .and_then(|r| r["operation_id"].as_str())
            .ok_or_else(|| bad("T17 COM1 list identity"))?;
        self.history_uart(format!("explain {original}\r").into_bytes(), sent)?;
        self.command("shutdown", 3)
    }
}
