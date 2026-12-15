//! T18 在自动 demo 的同一张专用 DATA 上扩展两次启动。Cocoa 沿用 T13 人工清单。
use super::*;

const DIRECTORY: &str = "archive";
const TEMP: &str = "/data/archive/temp.txt";
const KEPT: &str = "/data/archive/kept.txt";
const SECOND_NAME_MASK: u64 = 0xe5ac3d8b343d3959;
const TEXT_INK: [u8; 3] = [32, 47, 42];

pub(super) fn directories(complete: bool) -> &'static [&'static str] {
    if complete {
        &[DIRECTORY, "work"]
    } else {
        &[DIRECTORY]
    }
}

pub(super) fn fixture(complete: bool) -> Vec<Expected> {
    let mut files = super::fixture(complete);
    for i in 0..200 {
        files.push(Expected {
            id: "page",
            path: format!("{DIRECTORY}/p{i:03}.txt"),
            bytes: format!("fixture {i:03}\n").into_bytes(),
        });
    }
    if complete {
        files.push(Expected {
            id: "kept",
            path: format!("{DIRECTORY}/kept.txt"),
            bytes: PAYLOAD.as_bytes().to_vec(),
        });
    }
    files
}

impl Session {
    fn locate_result(&mut self, focus: &str, frame: &str) -> Result<()> {
        self.click(965, 140)?;
        // 鼠标释放已确认。定位还会异步返回一整页目录，只有完整 ITEM 记录才算读盘进展。
        let mut idle = Instant::now() + Duration::from_secs(3);
        loop {
            let (state, progress) = self.read_frame()?;
            let fields = fields(&state)?;
            if fields.get("focus") == Some(&focus) && number(&fields, "pending")? == 0 {
                break;
            }
            let now = Instant::now();
            if now >= self.deadline || now >= idle {
                return Err(bad(format!("directory locate deadline: {frame}")));
            }
            if progress && number(&fields, "pending")? != 0 {
                idle = now + Duration::from_secs(3);
            }
            thread::sleep(Duration::from_millis(5));
        }
        self.snapshot(frame)
    }

    fn preview_selected(&mut self, name: &str) -> Result<()> {
        self.tap("ret")?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot(name)?;
        self.tap("ret")?;
        self.wait_for_focus("Files")
    }

    pub(super) fn workflow_write(&mut self) -> Result<u64> {
        self.click(40, 138)?;
        self.wait_for_focus("DialogInput")?;
        self.type_text("work")?;
        self.tap("ret")?;
        self.wait_for_visible("work", 2)?;
        self.snapshot_file_details("t18-new-folder")?;
        self.click(450, 688)?;
        self.command("cp hello.txt archive/temp.txt", 3)?;
        self.command("mv archive/temp.txt archive/kept.txt", 4)?;
        self.type_text("pwd")?;
        self.locate_result("Files", "t18-located-rename")?;
        self.preview_selected("t18-write-preview")?;
        self.source_details("t18-file-source")?;
        self.tap("ret")?;
        self.click(590, 116)?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot("t18-terminal-source")?;
        self.tap("ret")?;
        self.wait_for_focus("Input")?;
        self.command("", 5)?; // 提交定位前的 pwd 草稿。
        for _ in 0..2 {
            self.click(445, 116)?;
        }
        self.locate_result("Locate", "t18-old-missing")?;
        self.click(450, 688)?;
        self.command("cp hello.txt archive/temp.txt", 6)?;
        for _ in 0..3 {
            self.click(445, 116)?;
        }
        self.snapshot("t18-before-stale")?;
        self.locate_result("Locate", "t18-old-recreated")?;
        self.click(330, 714)?; // To terminal 显式同步后才能相对删除 archive 内的文件。
        self.wait_for_focus("Input")?;
        self.command("pwd", 7)?;
        self.command("rm temp.txt", 8)?;
        Ok(9)
    }

    pub(super) fn workflow_reopen(&mut self) -> Result<u64> {
        self.command("ls archive", 4)?;
        self.snapshot("t18-reopened-records")?;
        let records = snapshot(&self.snapshots, "t18-reopened-records")?;
        let image = Ppm::read(&records.path)?;
        // 每条结构化记录可能折成多行，按实际显示的文件名选择第二条。
        let mut match_y = None;
        for y in (152..632).step_by(24) {
            if image.glyph_mask(421, y, "p001.txt", TEXT_INK)? == SECOND_NAME_MASK
                && match_y.replace(y).is_some()
            {
                return Err(bad("ambiguous p001.txt in visible terminal records"));
            }
        }
        let y = match_y.ok_or_else(|| bad("p001.txt missing from visible terminal records"))?;
        self.click(445, y as u64 + 3)?;
        self.wait_for_focus("Record")?;
        self.locate_result("Files", "t18-reopened-selection")?;
        self.click(450, 688)?;
        self.command("ls --next", 5)?;
        self.locate_result("Files", "t18-reopened-last")?;
        self.preview_selected("t18-reopened-preview")?;
        self.click(450, 688)?;
        self.command("cat archive/temp.txt", 6)?;
        Ok(7)
    }
}

fn operation<'a>(reply: &'a Value, boot: &str) -> Result<&'a str> {
    reply["operation_id"]
        .as_str()
        .filter(|id| {
            id.split_once(':').is_some_and(|(owner, seq)| {
                owner == boot && seq.parse::<u64>().is_ok_and(|n| n > 0)
            })
        })
        .ok_or_else(|| bad("T18 missing operation in current boot"))
}

fn preview(reply: &Value, boot: &str, screen: &Snapshot) -> Result<()> {
    operation(reply, boot)?;
    let frame = fields(&screen.frame)?;
    if reply["ok"] != true
        || frame.get("focus") != Some(&"CloseDetails")
        || number(&frame, "details")? != 1
        || reply["output"]
            != json!({"kind":"preview","encoding":"Text","text":PAYLOAD,"length":16,"truncated":false})
    {
        return Err(bad("T18 preview bytes differ from copied content"));
    }
    ink(screen, 16, 584, PAYLOAD, TEXT_INK, 0x50e8e869140f41c8)
}

pub(super) fn validate_write(
    replies: &[Value],
    details: &[Value],
    frames: &[Snapshot],
    boot: &str,
) -> Result<()> {
    let [copy, rename, original_cwd, recreate, synced_cwd, remove] = replies else {
        return Err(bad("T18 write reply count"));
    };
    let [folder, read, file_detail, terminal_detail] = details else {
        return Err(bad("T18 folder, preview and shared detail count"));
    };
    let created = &folder["output"]["record"];
    let folder_frame = fields(&snapshot(frames, "t18-new-folder")?.frame)?;
    let change = number(&folder_frame, "change")?;
    if folder["ok"] != true
        || change == 0
        || created["operation_id"] != format!("{boot}:{change}")
        || created["request_kind"] != "CreateDirectory"
        || created["target"] != "/data/work"
        || created["status"] != "Succeeded"
        || created["partial_effect"]["persistence_confirmed"] != true
    {
        return Err(bad("T18 folder creation identity or writeback"));
    };
    for (reply, kind, source, target, generation) in [
        (copy, "copied", TARGET, TEMP, 3),
        (rename, "renamed", TEMP, KEPT, 4),
        (recreate, "copied", TARGET, TEMP, 5),
    ] {
        operation(reply, boot)?;
        let out = &reply["output"];
        if reply["ok"] != true
            || out["kind"] != kind
            || out["source"] != source
            || out["reference"]["path"] != target
            || out["reference"]["boot_id"] != boot
            || out["reference"]["generation"] != generation
            || (kind == "copied" && (out["bytes"] != 16 || out["overwritten"] != false))
        {
            return Err(bad(format!("T18 {kind} target, generation or byte count")));
        }
    }
    for (reply, cwd) in [(original_cwd, "/data"), (synced_cwd, "/data/archive")] {
        if reply["ok"] != true || reply["output"] != json!({"kind":"directory","path":cwd}) {
            return Err(bad("T18 explicit directory sync or retained draft"));
        }
    }
    if remove["ok"] != true || remove["output"] != json!({"kind":"removed","path":TEMP}) {
        return Err(bad("T18 removed target"));
    }
    operation(remove, boot)?;
    preview(read, boot, snapshot(frames, "t18-write-preview")?)?;
    let origin = operation(rename, boot)?;
    for reply in [file_detail, terminal_detail] {
        let r = &reply["output"]["record"];
        if reply["ok"] != true
            || r["operation_id"] != origin
            || r["request_kind"] != "Rename"
            || r["source"] != TEMP
            || r["target"] != KEPT
            || r["status"] != "Succeeded"
            || r["partial_effect"]["persistence_confirmed"] != true
        {
            return Err(bad(
                "T18 file and terminal details must retain the original rename",
            ));
        }
    }
    if operation(read, boot)? == origin || copy["operation_id"] == recreate["operation_id"] {
        return Err(bad("T18 separate operation identities"));
    }

    let located = checkpoint(frames, "t18-located-rename", "Files", 1, 0)?;
    if number(&fields(&located.frame)?, "input_bytes")? != 3 {
        return Err(bad("T18 draft length after locate"));
    }
    check_name(located, "kept.txt", 0xbe5b547a5d3dcb56)?;
    let missing = checkpoint(frames, "t18-old-missing", "Locate", 1, 0)?;
    check_name(missing, "kept.txt", 0xbe5b547a5d3dcb56)?;
    ink(
        missing,
        12,
        740,
        "Locate: original path is gone.",
        [134, 89, 27],
        0x9ded6674430e39f5,
    )?;
    let before = snapshot(frames, "t18-before-stale")?;
    let row = number(&fields(&before.frame)?, "file_row")?;
    let stale = checkpoint(frames, "t18-old-recreated", "Locate", 2, row)?;
    if number(&fields(&before.frame)?, "selected")? != 2
        || number(&fields(&stale.frame)?, "selected")? != 2
        || number(&fields(&missing.frame)?, "selected")? != 2
    {
        return Err(bad("T18 old copy snapshot selection"));
    }
    check_name(stale, "temp.txt", 0xca1fa8cca0982190)?;
    ink(
        stale,
        12,
        740,
        "Stale reference. List again and reselect.",
        [134, 89, 27],
        0xe2d08ef9632fe28e,
    )
}

pub(super) fn validate_reopen(
    log: &str,
    replies: &[Value],
    frames: &[Snapshot],
    boot: &str,
) -> Result<()> {
    let [first, last, missing] = replies else {
        return Err(bad("T18 restart reply count"));
    };
    for (reply, count, more) in [(first, 200, true), (last, 1, false)] {
        operation(reply, boot)?;
        let out = &reply["output"];
        let rows = out["entries"]
            .as_array()
            .ok_or_else(|| bad("T18 restart missing directory records"))?;
        if reply["ok"] != true
            || out["kind"] != "files"
            || out["more"] != more
            || rows.len() != count
        {
            return Err(bad("T18 restart directory boundary"));
        }
        for (i, entry) in rows.iter().enumerate() {
            let (name, size) = if more {
                (format!("p{i:03}.txt"), 12)
            } else {
                ("kept.txt".into(), 16)
            };
            if entry["name"] != name
                || entry["kind"] != "File"
                || entry["size_bytes"] != size
                || entry["reference"]["path"] != format!("/data/archive/{name}")
                || entry["reference"]["boot_id"] != boot
            {
                return Err(bad(format!("T18 restart record {name}")));
            }
        }
    }
    operation(missing, boot)?;
    if missing["ok"] != false
        || missing["error"]["detail"]["code"] != "NotFound"
        || missing["error"]["detail"]["object"] != TEMP
    {
        return Err(bad("T18 deleted file on restart"));
    }
    let details = json_lines(log, "RR:T10:DETAIL ")?;
    let [read] = details.as_slice() else {
        return Err(bad("T18 restart preview count"));
    };
    preview(read, boot, snapshot(frames, "t18-reopened-preview")?)?;
    check_name(
        checkpoint(frames, "t18-reopened-selection", "Files", 200, 1)?,
        "p001.txt",
        SECOND_NAME_MASK,
    )?;
    check_name(
        checkpoint(frames, "t18-reopened-last", "Files", 1, 0)?,
        "kept.txt",
        0xbe5b547a5d3dcb56,
    )
}

fn snapshot<'a>(frames: &'a [Snapshot], name: &str) -> Result<&'a Snapshot> {
    frames
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| bad(format!("missing {name}")))
}
fn checkpoint<'a>(
    frames: &'a [Snapshot],
    name: &str,
    focus: &str,
    entries: u64,
    row: u64,
) -> Result<&'a Snapshot> {
    let s = snapshot(frames, name)?;
    let f = fields(&s.frame)?;
    if f.get("focus") != Some(&focus)
        || number(&f, "entries")? != entries
        || number(&f, "file_row")? != row
        || number(&f, "pending")? != 0
        || number(&f, "list_ok")? != 1
    {
        return Err(bad(format!("T18 {name} file selection or focus")));
    }
    Ok(s)
}
fn check_name(s: &Snapshot, name: &str, expected: u64) -> Result<()> {
    let f = fields(&s.frame)?;
    let visible = number(&f, "file_row")?
        .checked_sub(number(&f, "file_scroll")?)
        .ok_or_else(|| bad("T18 selected row outside viewport"))?;
    ink(s, 14, 152 + 24 * visible as usize, name, TEXT_INK, expected)
}
// 以锁定字体 10x20.bdf 的 BITMAP、从上到下从左至右计算独立 FNV-1a 字形掩码。
pub(in crate::vm_workbench) fn ink(
    s: &Snapshot,
    x: usize,
    y: usize,
    label: &str,
    color: [u8; 3],
    expected: u64,
) -> Result<()> {
    let image = Ppm::read(&s.path)?;
    if image.glyph_mask(x, y, label, color)? != expected {
        return Err(bad(format!("{} missing displayed {label:?}", s.name)));
    }
    Ok(())
}
