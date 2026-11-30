//! T19 的普通内核验收。从 QMP 和 COM1 提交命令，并由宿主独立核对表格及 DATA。
use super::{Session, Snapshot, bad, cases, fields, json_lines, key_event, number, power};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(crate) const MODE: &str = "t19-queries";
const ARCHIVE_ROWS: usize = 200;
const ROW_LIMIT: usize = 1000;
const HEAP_BYTES: u64 = 1024 * 1024;
const DIRECTORIES: [&str; 5] = ["archive", "mixed", "mixed/docs", "mixed/more", "bulk"];
const COMMANDS: [&str; 14] = [
    "help | where modifies == true | select name,modifies",
    "ls mixed | sort size_bytes | select name,size_bytes",
    "ls mixed | sort size_bytes desc | select name,size_bytes",
    "ls mixed | where size_bytes >= 2 | select name",
    "ls mixed | where size_bytes == null | select name",
    "ls archive",
    "ls archive | sort size_bytes desc | select name",
    "ls mixed | select name | sort size_bytes",
    "ls mixed | where size_bytes == '10'",
    "ls mixed | rm ten.txt",
    "ls --next",
    "ls bulk | where size_bytes == 1 | select size_bytes",
    "ls bulk | select size_bytes",
    "pwd",
];
const COMMON: usize = 11;
const FRAMES: [(usize, &str); 5] = [
    (1, "query-help"),
    (3, "query-descending"),
    (7, "query-cross-page"),
    (10, "query-preflight-error"),
    (13, "query-row-limit"),
];
const RECOVERED: &str = "query-input-recovered";

fn fixture() -> Vec<Expected> {
    let file = |id, path, size| Expected {
        id,
        path,
        bytes: vec![b'x'; size],
    };
    let mut files = vec![
        file("sample", "mixed/ten.txt".into(), 10),
        file("sample", "mixed/b.txt".into(), 2),
        file("sample", "mixed/a.txt".into(), 2),
        file("sample", "mixed/empty.txt".into(), 0),
    ];
    files.extend((0..ARCHIVE_ROWS).map(|i| file("archive", format!("archive/p{i:03}.txt"), 12)));
    files.push(file("tail", "archive/kept.txt".into(), 16));
    files.extend((0..=ROW_LIMIT).map(|i| {
        file(
            "bulk",
            format!("bulk/f{i:04}.txt"),
            if i == ROW_LIMIT { 2 } else { 1 },
        )
    }));
    files
}

pub(crate) fn execute(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, runner)?;
    let check = |runner: &mut Runner, mode| {
        vm_fat::tools_with_files(
            context,
            runner,
            manifest,
            &data,
            FatCheck {
                mode,
                files: fixture(),
                directories: DIRECTORIES.to_vec(),
            },
        )
    };
    check(runner, "prepare")?;
    let before = vm_fat::sha(&data, runner)?;
    vm::boot_workbench(runner, manifest, machine, source, &data, true, MODE)?;
    let after = vm_fat::sha(&data, runner)?;
    if before != after {
        return Err(bad("T19 read-only DATA changed"));
    }
    check(runner, "verify")?;
    vm_fat::outside_unchanged(source, &data, manifest)?;
    runner.record(&format!("t19_queries=pass row_limit=1000/1001 normal_shutdown=1 independent_fat=exact data_sha256_before={before} data_sha256_after={after}"))?;
    println!("T19 queries: COM1, workbench, row limits, heap and read-only DATA verified");
    Ok(())
}

fn uart_input() -> Vec<u8> {
    uart_commands()
        .flat_map(|line| line.bytes().chain(*b"\r"))
        .collect()
}

fn uart_commands() -> impl Iterator<Item = &'static str> {
    COMMANDS[..COMMON].iter().copied().chain(["pwd"])
}

impl Session {
    pub(super) fn query_poll(&mut self, state: &str) -> Result<bool> {
        if fields(state)?.get("power") == Some(&"failed") {
            return Err(bad("T19 normal shutdown blocked"));
        }
        if self.power_done {
            return Ok(false);
        }
        self.wait_for_file_count(3)?;
        self.click(35, 186)?;
        self.wait(|frame| Ok(number(&fields(frame)?, "file_row")? == 1))?;
        self.click(450, 688)?;
        self.wait_for_focus("Input")?;
        for (i, line) in COMMANDS.iter().enumerate() {
            if (COMMON..COMMANDS.len() - 1).contains(&i) {
                self.query_row_limit_command(line, (i + 1) as u64)?;
            } else {
                self.command(line, (i + 1) as u64)?;
            }
            if let Some((_, name)) = FRAMES.iter().find(|(count, _)| *count == i + 1) {
                self.snapshot(name)?;
            }
        }
        // 保持图形操作编号与键鼠重放相同，完成图形查询后再提交 COM1 查询。
        self.console_input(uart_input())?;
        self.type_text("pwx")?;
        self.tap("backspace")?;
        self.type_text("d")?;
        // 核对串口大查询后的实际堆峰值与仍可编辑的图形输入。
        self.snapshot(RECOVERED)?;
        self.tap("esc")?;
        self.command("shutdown", (COMMANDS.len() + 1) as u64)?;
        self.power_done = true;
        Ok(false)
    }

    fn query_row_limit_command(&mut self, line: &str, count: u64) -> Result<()> {
        self.type_text(line)?;
        let releases = number(&fields(&self.state()?)?, "releases")?;
        // 同步目录扫描可能跨过普通键回复时限。回车的两条事件先入队，再等实际查询结束。
        self.send(json!([key_event("ret", true), key_event("ret", false)]))?;
        self.wait_until(self.deadline, |state| {
            let frame = fields(state)?;
            Ok(number(&frame, "releases")? == releases + 1
                && number(&frame, "results")? == count
                && number(&frame, "pending")? == 0)
        })?;
        Ok(())
    }
}

fn table(columns: &[(&str, &str, bool)], records: Value) -> Value {
    let schema = columns
        .iter()
        .map(|(name, ty, nullable)| json!({"name":name,"type":ty,"nullable":nullable}))
        .collect::<Vec<_>>();
    json!({"kind":"table","schema":schema,"records":records,"truncated":false})
}

enum Expectation {
    Output(Value),
    Error(Value),
    ArchivePage,
    ArchiveTail,
}

fn expectations() -> [(u64, Expectation); COMMANDS.len()] {
    use Expectation::*;
    let name = ("name", "string", false);
    let size = ("size_bytes", "u64", true);
    let names = |rows| Output(table(&[name], rows));
    let query_error =
        |stage, code, token| Error(json!({"kind":"query","stage":stage,"code":code,"token":token}));
    let archive = [json!(["kept.txt"])]
        .into_iter()
        .chain((0..ARCHIVE_ROWS).map(|i| json!([format!("p{i:03}.txt")])))
        .collect::<Vec<_>>();
    [
        (
            0,
            Output(table(
                &[name, ("modifies", "bool", false)],
                json!([
                    ["sync", true],
                    ["reboot", true],
                    ["shutdown", true],
                    ["write", true],
                    ["mkdir", true],
                    ["rm", true],
                    ["mv", true],
                    ["cp", true]
                ]),
            )),
        ),
        (
            1,
            Output(table(
                &[name, size],
                json!([
                    ["empty.txt", 0],
                    ["b.txt", 2],
                    ["a.txt", 2],
                    ["ten.txt", 10],
                    ["docs", null],
                    ["more", null]
                ]),
            )),
        ),
        (
            1,
            Output(table(
                &[name, size],
                json!([
                    ["ten.txt", 10],
                    ["b.txt", 2],
                    ["a.txt", 2],
                    ["empty.txt", 0],
                    ["docs", null],
                    ["more", null]
                ]),
            )),
        ),
        (1, names(json!([["ten.txt"], ["b.txt"], ["a.txt"]]))),
        (1, names(json!([["docs"], ["more"]]))),
        (1, ArchivePage),
        (2, names(json!(archive))),
        (0, query_error(3, "UnknownField", "size_bytes")),
        (0, query_error(2, "TypeMismatch", "size_bytes")),
        (0, query_error(2, "UnsupportedTransform", "rm")),
        (1, ArchiveTail),
        (6, Output(table(&[size], json!(vec![[1]; ROW_LIMIT])))),
        (
            6,
            Error(json!({"kind":"query","stage":2,"code":"RowLimit","limit":1000,"observed":1001})),
        ),
        (0, Output(json!({"kind":"directory","path":"/data"}))),
    ]
}

fn verify_archive(
    output: &Value,
    first: bool,
    boot: &str,
    volume: &mut Option<String>,
) -> Result<()> {
    let entries = output["entries"]
        .as_array()
        .ok_or_else(|| bad("T19 expected a paged directory"))?;
    if output["kind"] != "files"
        || output["more"] != first
        || entries.len() != if first { ARCHIVE_ROWS } else { 1 }
    {
        return Err(bad("T19 original archive cursor changed"));
    }
    for (i, entry) in entries.iter().enumerate() {
        let name = if first {
            format!("p{i:03}.txt")
        } else {
            "kept.txt".into()
        };
        let reference = &entry["reference"];
        let owner = reference["volume"]
            .as_str()
            .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| bad("T19 missing file reference volume"))?;
        let volume = volume.get_or_insert_with(|| owner.to_owned());
        if entry["name"] != name
            || entry["kind"] != "File"
            || entry["size_bytes"] != if first { 12 } else { 16 }
            || reference["boot_id"] != boot
            || owner != volume.as_str()
            || reference["generation"] != 0
            || reference["path"] != format!("/data/archive/{name}")
        {
            return Err(bad(format!("T19 wrong plain ls record for {name}")));
        }
    }
    Ok(())
}

fn verify_replies(
    replies: &[Value],
    boot: &str,
    sequence: &mut u64,
    volume: &mut Option<String>,
    graphical: bool,
) -> Result<()> {
    let selected = COMMANDS
        .into_iter()
        .zip(expectations())
        .enumerate()
        .filter_map(|(i, expected)| {
            (graphical || i < COMMON || i == COMMANDS.len() - 1).then_some(expected)
        });
    let count = if graphical {
        COMMANDS.len()
    } else {
        COMMON + 1
    };
    if replies.len() != count {
        return Err(bad("T19 query reply count"));
    }
    for (i, (reply, (command, (reads, expected)))) in replies.iter().zip(selected).enumerate() {
        *sequence += reads;
        let id = if reads == 0 {
            Value::Null
        } else {
            json!(format!("{boot}:{sequence}"))
        };
        if reply["schema"] != "radishroot.command.v1"
            || reply["command_id"] != i + 1
            || reply["operation_id"] != id
        {
            return Err(bad(format!("T19 reply identity for {command}")));
        }
        let matches = match expected {
            Expectation::Output(output) => reply["ok"] == true && reply["output"] == output,
            Expectation::Error(error) => {
                reply["ok"] == false && reply["error"] == error && reply.get("output").is_none()
            }
            Expectation::ArchivePage | Expectation::ArchiveTail => {
                verify_archive(
                    &reply["output"],
                    matches!(expected, Expectation::ArchivePage),
                    boot,
                    volume,
                )?;
                reply["ok"] == true
            }
        };
        if !matches {
            return Err(bad(format!("T19 independent expectation for {command}")));
        }
    }
    Ok(())
}

pub(super) fn validate(
    directory: &Path,
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
) -> Result<()> {
    cases::live_device(output, true)?;
    let file_pane = output
        .lines()
        .filter(|line| line.starts_with("RR:T11:PAGE "))
        .collect::<Vec<_>>();
    let [initial_list] = file_pane.as_slice() else {
        return Err(bad("T19 file pane changed"));
    };
    let initial_list = fields(initial_list)?;
    if number(&initial_list, "generation")? != 0 || number(&initial_list, "ok")? != 1 {
        return Err(bad("T19 file pane list failed"));
    }
    let mut sequence = number(&initial_list, "query")?;
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let gui = json_lines(output, "RR:T10:REPLY ")?;
    let (shutdown, gui) = gui
        .split_last()
        .ok_or_else(|| bad("T19 missing workbench replies"))?;
    let uart = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let mut volume = None;
    verify_replies(gui, &boot, &mut sequence, &mut volume, true)?;
    verify_replies(&uart, &boot, &mut sequence, &mut volume, false)?;
    if shutdown["operation_id"] != format!("{boot}:{}", sequence + 1)
        || shutdown["command_id"] != COMMANDS.len() + 1
    {
        return Err(bad("T19 shutdown operation identity"));
    }
    power::validate_request(output, shutdown, "Shutdown")?;
    let receipts = output
        .lines()
        .filter_map(|line| line.strip_prefix("RR:CONSOLE:INPUT seq="));
    let input_bytes = uart_input().len();
    if !receipts.eq((1..=input_bytes).map(|i| i.to_string()))
        || output.contains("RR:CONSOLE:INPUT_ERROR ")
    {
        return Err(bad("T19 COM1 input receipts"));
    }

    let expected_frames = [(0, "workbench-initial")]
        .into_iter()
        .chain(FRAMES)
        .chain([(COMMANDS.len(), RECOVERED)]);
    if snapshots.len() != FRAMES.len() + 2 {
        return Err(bad("T19 missing screen evidence"));
    }
    for ((count, name), snapshot) in expected_frames.zip(snapshots) {
        let frame = fields(&snapshot.frame)?;
        let draft = if name == RECOVERED { 3 } else { 0 };
        if snapshot.name != name
            || number(&frame, "results")? != count as u64
            || number(&frame, "input_bytes")? != draft
            || frame.get("focus") != Some(&"Input")
            || number(&frame, "file_row")? != u64::from(count != 0)
            || number(&frame, "resets")? != 0
        {
            return Err(bad(format!("T19 screen state for {name}")));
        }
    }
    let mut peak = 0;
    for frame in output
        .lines()
        .filter(|line| line.starts_with("RR:T10:FRAME "))
    {
        let f = fields(frame)?;
        let reported = number(&f, "heap_peak")?;
        if reported < peak || reported < number(&f, "heap")? || reported > HEAP_BYTES {
            return Err(bad("T19 guest heap measurement"));
        }
        peak = reported;
    }
    let initial_peak = number(&fields(&snapshots[0].frame)?, "heap_peak")?;
    let recovery_peak = number(&fields(&snapshots.last().unwrap().frame)?, "heap_peak")?;
    if recovery_peak <= initial_peak {
        return Err(bad("T19 query heap peak did not increase"));
    }
    let report = json!({"boot_id": boot, "heap_limit": HEAP_BYTES, "initial_peak": initial_peak,
        "peak_after_queries": recovery_peak, "peak_through_shutdown": peak, "com1_input_bytes": input_bytes});
    fs::write(
        directory.join("t19-query-memory.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| bad(e.to_string()))?,
    )?;
    Ok(())
}
