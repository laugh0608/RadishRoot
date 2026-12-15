//! T23 在真实复制尚未写回时通过工作台和 COM1 提交诊断。
use super::{Ppm, Session, Snapshot, bad, cases, fields, json_lines, key_event, number};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_graphics::read_serial,
    vm_storage,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(super) const MODE: &str = "t23-copy-progress";
const LENGTH: usize = 2 * 1024 * 1024 + 17;
const COM1_COPY: &[u8] = b"cp --overwrite source.bin clone.bin\r";

pub(super) fn fixture(length: usize, after: bool) -> Vec<Expected> {
    let bytes: Vec<u8> = (0..length)
        .map(|at| ((at * 17 + at / 251 + 31) % 256) as u8)
        .collect();
    let mut files = vec![Expected {
        id: "source",
        path: "source.bin".into(),
        bytes: bytes.clone(),
    }];
    if after {
        files.push(Expected {
            id: "clone",
            path: "clone.bin".into(),
            bytes,
        });
    }
    files
}

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &Path,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, r)?;
    let check = |r: &mut Runner, mode, after| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: fixture(LENGTH, after),
                directories: vec![],
            },
        )
    };
    check(r, "prepare", false)?;
    let before = vm_fat::sha(&data, r)?;
    vm::boot_workbench(r, m, machine, source, &data, false, MODE)?;
    let after = vm_fat::sha(&data, r)?;
    if before == after {
        return Err(bad("T23 copy disk unchanged"));
    }
    check(r, "verify", true)?;
    vm_fat::outside_unchanged(source, &data, m)?;
    r.record(&format!("t23_copy_progress=pass payload_bytes={LENGTH} data_sha256_before={before} data_sha256_after={after} independent_fat=exact"))?;
    println!(
        "T23 copy progress: both query inputs responded before copy completion and FAT readback matched"
    );
    Ok(())
}

impl Session {
    pub(super) fn copy_progress_poll(&mut self) -> Result<bool> {
        if self.power_done {
            return Ok(false);
        }
        self.type_text("cp source.bin clone.bin")?;
        self.send(json!([key_event("ret", true), key_event("ret", false)]))?;
        let progress = self.wait(|line| {
            let f = fields(line)?;
            Ok(number(&f, "copy_operation")? != 0 && number(&f, "copy_bytes")? != 0)
        })?;
        let sequence = number(&fields(&progress)?, "copy_operation")?;
        self.snapshot("t23-copy-in-progress")?;
        self.command("system", 1)?;
        self.snapshot("t23-copy-workbench-query")?;
        let output = read_serial(&self.serial)?;
        let ready = output
            .lines()
            .find(|line| line.starts_with("RR:CONSOLE:READY "))
            .ok_or_else(|| bad("T23 copy COM1 not ready"))?;
        let ready = fields(ready)?;
        let boot = ready
            .get("boot_id")
            .ok_or_else(|| bad("T23 copy boot identity"))?;
        let queries = format!("inspect operation {boot}:{sequence}\rls\r").into_bytes();
        let first_receipts = queries.len();
        self.console_input_batched(queries, 8)?;
        fs::rename(
            self.directory.join("console-input.bin"),
            self.directory.join("copy-query-input.bin"),
        )?;
        self.wait_until(self.deadline, |line| {
            let f = fields(line)?;
            Ok(number(&f, "copy_operation")? == 0
                && number(&f, "results")? == 2
                && number(&f, "pending")? == 0)
        })?;
        self.wait_for_visible("clone.bin", 1)?;
        self.snapshot("t23-copy-committed")?;
        self.console_input_batched_after(COM1_COPY.to_vec(), 8, first_receipts)?;
        self.wait(|line| {
            let f = fields(line)?;
            Ok(number(&f, "copy_operation")? == 5 && number(&f, "copy_bytes")? != 0)
        })?;
        self.command("operations", 3)?;
        self.snapshot("t23-com1-copy-workbench-query")?;
        self.wait_until(self.deadline, |line| {
            let f = fields(line)?;
            Ok(number(&f, "copy_operation")? == 0 && number(&f, "list_generation")? == 2)
        })?;
        self.wait_for_visible("clone.bin", 2)?;
        self.snapshot("t23-com1-copy-committed")?;
        self.power_done = true;
        self.command("shutdown", 4)?;
        Ok(false)
    }
}

pub(super) fn validate(output: &str, boot: [u8; 16], frames: &[Snapshot]) -> Result<()> {
    cases::live_device(output, false)?;
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let id = format!("{boot}:3");
    let serial_id = format!("{boot}:5");
    let gui = json_lines(output, "RR:T10:REPLY ")?;
    let serial = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let ([system, finished, operations, power], [active, busy, serial_finished]) =
        (gui.as_slice(), serial.as_slice())
    else {
        return Err(bad("T23 copy reply counts"));
    };
    if system["command_id"] != 2
        || system["output"]["records"][0][2] != boot
        || !system["operation_id"].is_null()
        || finished["command_id"] != 1
        || finished["operation_id"] != id
        || finished["output"]["kind"] != "copied"
        || finished["output"]["bytes"] != LENGTH
        || finished["output"]["reference"]["path"] != "/data/clone.bin"
        || finished["output"]["reference"]["generation"] != 1
        || power["output"]["action"] != "Shutdown"
    {
        return Err(bad("T23 workbench copy origin or result"));
    }
    let record = &active["output"]["record"];
    prove_running_record(record, &id)?;
    prove_running_record(&operations["output"]["records"][4], &serial_id)?;
    if active["ok"] != true
        || !active["operation_id"].is_null()
        || busy["ok"] != false
        || busy["error"]["kind"] != "Busy"
        || !busy["operation_id"].is_null()
    {
        return Err(bad("T23 COM1 diagnostic or busy gate output"));
    }
    if serial_finished["operation_id"] != serial_id
        || serial_finished["command_id"] != 3
        || serial_finished["output"]["kind"] != "copied"
        || serial_finished["output"]["bytes"] != LENGTH
        || serial_finished["output"]["overwritten"] != true
        || serial_finished["output"]["reference"]["generation"] != 2
    {
        return Err(bad("T23 COM1 copy origin or completed overwrite"));
    }
    let active_line = output
        .lines()
        .position(|line| line.starts_with("RR:CONSOLE:REPLY "));
    let copied_line = output
        .lines()
        .position(|line| line.starts_with("RR:T10:REPLY ") && line.contains("\"kind\":\"copied\""));
    if !matches!((active_line, copied_line), (Some(view), Some(copy)) if view < copy) {
        return Err(bad("T23 diagnostic arrived after copy"));
    }
    let [
        _,
        progress,
        query,
        committed,
        serial_query,
        serial_committed,
    ] = frames
    else {
        return Err(bad("T23 copy frame count"));
    };
    for (frame, label) in [
        (progress, "t23-copy-in-progress"),
        (query, "t23-copy-workbench-query"),
    ] {
        let state = fields(&frame.frame)?;
        if frame.name != label
            || number(&state, "copy_operation")? != 3
            || number(&state, "copy_bytes")? == 0
            || number(&state, "list_generation")? != 0
            || number(&state, "entries")? != 1
        {
            return Err(bad(format!(
                "T23 {label} directory snapshot changed prematurely"
            )));
        }
    }
    let state = fields(&committed.frame)?;
    if number(&state, "copy_operation")? != 0
        || number(&state, "list_generation")? != 1
        || number(&state, "entries")? != 2
        || number(&state, "change")? != 3
    {
        return Err(bad("T23 copy generation or refreshed directory"));
    }
    let running_serial = fields(&serial_query.frame)?;
    let committed_serial = fields(&serial_committed.frame)?;
    if number(&running_serial, "copy_operation")? != 5
        || number(&running_serial, "list_generation")? != 1
        || number(&running_serial, "entries")? != 2
        || number(&committed_serial, "copy_operation")? != 0
        || number(&committed_serial, "list_generation")? != 2
        || number(&committed_serial, "change")? != 5
    {
        return Err(bad("T23 COM1 copy directory state"));
    }
    let first = live_bar(output, progress, query, 3)?;
    let second = live_bar(output, query, committed, 3)?;
    if second <= first {
        return Err(bad("copy bar did not advance during the workbench query"));
    }
    live_bar(output, serial_query, serial_committed, 5)?;
    for snapshot in [committed, serial_committed] {
        let image = Ppm::read(&snapshot.path)?;
        for x in 12..1012 {
            if image.pixel(x, 57)? != [239, 242, 239] {
                return Err(bad("active copy bar remained after commit"));
            }
        }
    }
    Ok(())
}

// 1024×768 工作台中，逐像素检查整条轨道，验证填充连续且剩余区域为底色。
pub(super) fn bar_width(image: &Ppm, ink: [u8; 3]) -> Result<usize> {
    let mut filled = 0;
    for x in 12..1012 {
        let pixel = image.pixel(x, 57)?;
        if pixel == ink && x == 12 + filled {
            filled += 1;
        } else if pixel != [176, 190, 181] {
            return Err(bad(format!("unexpected copy bar pixel at x={x}")));
        }
        if image.pixel(x, 56)? != pixel || image.pixel(x, 58)? != pixel {
            return Err(bad("inconsistent copy bar height"));
        }
    }
    Ok(filled)
}

fn live_bar(output: &str, snap: &Snapshot, next: &Snapshot, id: u64) -> Result<usize> {
    let image = Ppm::read(&snap.path)?;
    let width = bar_width(&image, [64, 115, 93])?;
    // 从同一张截图的字形读取分子，避免用截屏前后的另一个字节数验证填充。
    let ink = [91, 108, 99];
    let mut x = 12 + format!("Copy #{id}  Copy   ").len() * 10;
    let mut accepted = 0u64;
    // 对应 10x20.bdf 中从 0 至 9 的十个字形。
    let digits = [
        0x8b8cb39ea2f082bd,
        0x7a456e808ad7384e,
        0x76bd8e67b4ddc298,
        0x245a4e700b420cce,
        0x7f8c647606c5c13d,
        0x0fba14f8a229f6e1,
        0xb12ab610ec11ae16,
        0x2c06746cecdddc6d,
        0x683863be974330c1,
        0x64a835537d1ef0c8,
    ];
    for _ in 0..LENGTH.to_string().len() {
        let mask = image.glyph_mask(x, 60, "0", ink)?;
        let Some(digit) = digits.iter().position(|&digit| digit == mask) else {
            break;
        };
        accepted = accepted * 10 + digit as u64;
        x += 10;
    }
    if image.glyph_mask(x, 60, " / 2097169 bytes", ink)? != 0xa3b70b58796a6da3
        || !(1..1000).contains(&width)
        || width as u64 != accepted * 1000 / LENGTH as u64
    {
        return Err(bad(format!(
            "{}: width {width} disagrees with displayed bytes {accepted}",
            snap.name
        )));
    }
    let start = number(&fields(&snap.frame)?, "generation")?;
    let end = number(&fields(&next.frame)?, "generation")?;
    // QMP 截屏时来宾仍在复制。只接受本次截屏至下一采样间实际呈现的同一操作字节数。
    for line in output.lines().filter(|s| s.starts_with("RR:T10:FRAME ")) {
        let frame = fields(line)?;
        if (start..end).contains(&number(&frame, "generation")?)
            && number(&frame, "copy_operation")? == id
            && number(&frame, "copy_bytes")? == accepted
        {
            return Ok(width);
        }
    }
    Err(bad(format!(
        "{}: bar width {width} has no matching live byte count",
        snap.name
    )))
}

fn prove_running_record(record: &Value, id: &str) -> Result<()> {
    let bytes = record["partial_effect"]["written_bytes"]
        .as_u64()
        .unwrap_or(0);
    if record["operation_id"] != id
        || record["status"] != "Running"
        || record["stage"] != "Copy"
        || record["total_bytes"] != LENGTH
        || bytes == 0
        || bytes >= LENGTH as u64
        || !bytes.is_multiple_of(4096)
        || record["partial_effect"]["persistence_confirmed"] != false
    {
        return Err(bad("T23 COM1 did not observe the live uncommitted copy"));
    }
    Ok(())
}
