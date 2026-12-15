//! T16 在普通内核上用键鼠与串口读取同一张只读盘，再由独立 FAT 工具核对。
use super::{Ppm, Session, Snapshot, bad, cases, fields, json_lines, key_event, number, power};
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
use std::{collections::BTreeSet, path::Path};

pub(crate) const MODE: &str = "t16-previews";
const LIMIT: usize = 64 * 1024;
const SAMPLES: [&str; 6] = [
    "small.txt",
    "long.txt",
    "binary.bin",
    "invalid.txt",
    "甲.txt",
    "乙.txt",
];
const FRAMES: [&str; 6] = [
    "short",
    "truncated",
    "binary",
    "invalid",
    "first-name",
    "second-name",
];

fn fixture() -> Vec<Expected> {
    // 第 65536 个字节是完整文件中“根”的首字节。可显示的样本恰好止于 END。
    let mut large = b"START\n".to_vec();
    large.resize(LIMIT - 5, b'x');
    large.extend_from_slice("\nEND根 after the sample\n".as_bytes());
    let bodies = [
        b"short text\n".to_vec(),
        large,
        vec![b'x', 0, b'y'],
        vec![b'x', 0xff, b'y'],
        b"first original\n".to_vec(),
        b"other original\n".to_vec(),
    ];
    let mut files: Vec<_> = SAMPLES
        .into_iter()
        .zip(bodies)
        .map(|(path, bytes)| Expected {
            id: "sample",
            path: path.into(),
            bytes,
        })
        .collect();
    for i in files.len()..201 {
        files.push(Expected {
            id: "page",
            path: format!("p{i:03}.txt"),
            bytes: format!("entry {i}\n").into_bytes(),
        });
    }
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
                directories: vec![],
            },
        )
    };
    check(runner, "prepare")?;
    let before = vm_fat::sha(&data, runner)?;
    vm::boot_workbench(runner, manifest, machine, source, &data, true, MODE)?;
    if vm_fat::sha(&data, runner)? != before {
        return Err(bad("T16 read-only disk changed"));
    }
    check(runner, "verify")?;
    vm_fat::outside_unchanged(source, &data, manifest)?;
    runner.record(&format!("t16_previews=pass pages=200+1 previews=6 normal_shutdown=1 disk_sha256={before} independent_fat=exact"))?;
    println!("T16 previews, directory pages and independent read-only FAT verified");
    Ok(())
}

impl Session {
    pub(super) fn preview_poll(&mut self, state: &str) -> Result<bool> {
        if fields(state)?.get("power") == Some(&"failed") {
            return Err(bad("T16 normal shutdown blocked"));
        }
        if self.power_done {
            return Ok(false);
        }
        self.wait_for_file_count(200)?;
        self.type_text("pwd")?;
        self.drag_file_list()?;
        for (row, frame) in FRAMES.iter().enumerate() {
            self.click(36, 162 + row as u64 * 24)?;
            if row == 0 {
                self.click(290, 116)?;
            } else {
                self.tap("ret")?;
            }
            self.wait_for_focus("CloseDetails")?;
            self.snapshot(frame)?;
            if *frame == "truncated" {
                self.tap("end")?;
                self.snapshot("sample-end")?;
                self.tap("home")?;
                self.snapshot("sample-home")?;
            }
            self.tap("esc")?;
            self.wait_for_focus("Files")?;
        }
        self.click(450, 688)?;
        self.command("", 1)?; // 提交预览前留下的 pwd 草稿。
        self.command("ls", 2)?;
        self.command("ls --next", 3)?;
        self.click(35, 642)?; // 首页底部可见行，继续用真实方向键滚动。
        self.scroll_to_last_file()?;
        self.snapshot("first-page-end")?;
        self.tap("tab")?;
        self.tap("tab")?;
        self.wait_for_focus("NextPage")?;
        self.tap("ret")?;
        self.wait_for_file_count(1)?;
        self.snapshot("last-page")?;
        self.click(35, 162)?;
        self.tap("ret")?;
        self.wait_for_focus("CloseDetails")?;
        self.snapshot("last-file")?;
        self.tap("esc")?;
        self.click(450, 688)?;
        let mut results = 3;
        for path in SAMPLES[..4].iter().chain([&"p200.txt"]) {
            results += 1;
            self.command(&format!("preview {path}"), results)?;
        }
        // US 键盘不能输入这两个原名；通过同一 guest 的串口终端提交原始 UTF-8。
        // 放在所有截帧之后，宿主键鼠重放与 guest 有相同的操作编号序列。
        self.console_input(
            format!("preview {}\rpreview {}\r", SAMPLES[4], SAMPLES[5]).into_bytes(),
        )?;
        self.command("shutdown", results + 1)?;
        self.power_done = true;
        Ok(false)
    }

    fn drag_file_list(&mut self) -> Result<()> {
        self.move_pointer(396, 162)?;
        self.left_button(true)?;
        self.move_pointer(396, 398)?;
        self.snapshot("scrollbar-middle")?;
        self.move_pointer(450, 742)?;
        self.left_button(false)?;
        self.move_pointer(36, 162)?;
        self.snapshot("scrollbar-bottom")?;
        // 松键后移动到第一条可见记录，点击应选中 p178.txt。
        self.click(36, 162)?;
        self.move_pointer(396, 642)?;
        self.left_button(true)?;
        self.move_pointer(396, 110)?;
        self.left_button(false)?;
        self.snapshot("scrollbar-top")?;
        self.click(36, 162)?;
        self.click(52, 141)?;
        self.wait_for_focus("DialogInput")?;
        self.move_pointer(396, 162)?;
        self.left_button(true)?;
        self.move_pointer(396, 642)?;
        self.left_button(false)?;
        self.snapshot("scrollbar-modal")?;
        self.tap("esc")?;
        self.wait_for_focus("Files")
    }

    fn scroll_to_last_file(&mut self) -> Result<()> {
        self.wait_for_focus("Files")?;
        let state = self.state()?;
        let frame = fields(&state)?;
        let mut row = number(&frame, "file_row")?;
        let mut releases = number(&frame, "releases")?;
        while row < 199 {
            // 方向键带 E0 前缀，每次按下与释放共 5 个扫描码字节。
            let count = (199 - row).min(2);
            let mut events = Vec::new();
            for _ in 0..count {
                events.extend([key_event("down", true), key_event("down", false)]);
            }
            self.send(Value::Array(events))?;
            row += count;
            releases += count;
            self.wait(|s| {
                let frame = fields(s)?;
                Ok(number(&frame, "file_row")? == row && number(&frame, "releases")? == releases)
            })?;
        }
        self.wait(|s| Ok(number(&fields(s)?, "file_scroll")? > 0))?;
        Ok(())
    }
}

pub(super) fn validate(output: &str, boot: [u8; 16], snapshots: &[Snapshot]) -> Result<()> {
    cases::live_device(output, true)?;
    let replies = json_lines(output, "RR:T10:REPLY ")?;
    let details = json_lines(output, "RR:T10:DETAIL ")?;
    let console = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let [
        pwd,
        first,
        last,
        short,
        long,
        binary,
        invalid,
        tail,
        shutdown,
    ] = replies.as_slice()
    else {
        return Err(bad("T16 graphical terminal reply count"));
    };
    if pwd["ok"] != true
        || pwd["output"] != json!({"kind":"directory","path":"/data"})
        || console.len() != 2
        || details.len() != 7
    {
        return Err(bad("T16 preserved draft or preview reply count"));
    }
    let boot = format!("{:032x}", u128::from_be_bytes(boot));
    let files = fixture();
    validate_pages(output, first, last, &files, &boot)?;
    let mut ids = BTreeSet::new();
    for ((index, terminal), gui) in [
        (0, short),
        (1, long),
        (2, binary),
        (3, invalid),
        (4, &console[0]),
        (5, &console[1]),
        (200, tail),
    ]
    .into_iter()
    .zip(&details)
    {
        let file = &files[index];
        let (encoding, text) = match index {
            2 => ("Binary", None),
            3 => ("InvalidUtf8", None),
            1 => (
                "Text",
                Some(std::str::from_utf8(&file.bytes[..LIMIT - 1]).unwrap()),
            ),
            _ => ("Text", Some(std::str::from_utf8(&file.bytes).unwrap())),
        };
        let expected = json!({"kind":"preview", "encoding":encoding, "length":file.bytes.len().min(LIMIT),
            "truncated":index == 1, "text":text});
        for reply in [gui, terminal] {
            let id = reply["operation_id"]
                .as_str()
                .and_then(|id| id.split_once(':'));
            if reply["ok"] != true
                || reply["output"] != expected
                || !id.is_some_and(|(owner, seq)| {
                    owner == boot && seq.parse::<u64>().is_ok_and(|n| n > 0 && ids.insert(n))
                })
            {
                return Err(bad(format!(
                    "T16 preview content or operation identity: {}",
                    file.path
                )));
            }
        }
    }
    validate_frames(snapshots)?;
    power::validate_request(output, shutdown, "Shutdown")
}

fn validate_pages(
    output: &str,
    first: &Value,
    last: &Value,
    files: &[Expected],
    boot: &str,
) -> Result<()> {
    let pages = output
        .lines()
        .filter(|l| l.starts_with("RR:T11:PAGE "))
        .collect::<Vec<_>>();
    let [first_query, last_query] = pages.as_slice() else {
        return Err(bad("T16 file pane page count"));
    };
    for (query, reply, expected, more) in [
        (*first_query, first, &files[..200], true),
        (*last_query, last, &files[200..], false),
    ] {
        let frame = fields(query)?;
        if number(&frame, "generation")? != 0 || number(&frame, "ok")? != 1 {
            return Err(bad("T16 file pane generation or list error"));
        }
        let prefix = format!("RR:T11:ITEM query={} name=", number(&frame, "query")?);
        let names = output
            .lines()
            .filter_map(|l| l.strip_prefix(&prefix))
            .collect::<Vec<_>>();
        let list = &reply["output"];
        let entries = list["entries"]
            .as_array()
            .ok_or_else(|| bad("T16 missing directory entries"))?;
        if reply["ok"] != true
            || list["kind"] != "files"
            || list["more"] != more
            || entries.len() != expected.len()
            || names.len() != expected.len()
        {
            return Err(bad("T16 page boundary or continuation"));
        }
        for ((entry, name), file) in entries.iter().zip(names).zip(expected) {
            let hex: String = file.path.bytes().map(|b| format!("{b:02x}")).collect();
            let reference = &entry["reference"];
            if name != hex
                || entry["name"] != file.path
                || entry["kind"] != "File"
                || entry["size_bytes"] != file.bytes.len()
                || reference["boot_id"] != boot
                || reference["generation"] != 0
                || reference["path"] != format!("/data/{}", file.path)
            {
                return Err(bad(format!("T16 page order or reference: {}", file.path)));
            }
        }
    }
    Ok(())
}

fn validate_frames(snapshots: &[Snapshot]) -> Result<()> {
    let image = |name| {
        let frame = snapshots
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| bad(format!("missing T16 frame {name}")))?;
        let image = Ppm::read(&frame.path)?;
        if (image.width, image.height) != (1024, 768) {
            return Err(bad(format!("T16 screen geometry: {name}")));
        }
        Ok(image)
    };
    // 1024×768 时首页能显示 22 行，200 项的最后窗口从索引 178 开始。
    // 对照滑块与轨道的实色像素，取样点避开指针及模态窗口。
    for (name, scroll, row, focus, down, thumb_y) in [
        ("scrollbar-middle", 89, 0, "Files", 1, 415),
        ("scrollbar-bottom", 178, 0, "Files", 0, 670),
        ("scrollbar-top", 0, 178, "Files", 0, 165),
        ("scrollbar-modal", 0, 0, "DialogInput", 0, 165),
    ] {
        let snap = snapshots
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| bad(format!("missing frame {name}")))?;
        let frame = fields(&snap.frame)?;
        let img = image(name)?;
        if number(&frame, "file_scroll")? != scroll
            || number(&frame, "file_row")? != row
            || number(&frame, "left")? != down
            || frame.get("focus") != Some(&focus)
            || number(&frame, "input_bytes")? != 3
            || number(&frame, "pending")? != 0
            || img.pixel(389, thumb_y)? != [36, 99, 80]
            || img.pixel(389, if scroll == 0 { 660 } else { 160 })? != [176, 190, 181]
        {
            return Err(bad(format!("file list drag state or pixels: {name}")));
        }
    }
    let top = image("truncated")?;
    let end = image("sample-end")?;
    let home = image("sample-home")?;
    if top.pixels != home.pixels || top.pixels == end.pixels {
        return Err(bad("T16 Home/End did not restore/change the preview"));
    }
    let first = image("first-name")?;
    let other = image("second-name")?;
    // 详情正文首行是原路径的显示投影，两份文件的同名占位应逐像素相等。
    let path_line = 512 * 1024 * 3..536 * 1024 * 3;
    if first.pixels[path_line.clone()] != other.pixels[path_line] {
        return Err(bad("T16 missing glyphs did not display identically"));
    }
    // 固定 10x20 字体中问号的可见点阵，位置紧随 /data/ 的六个字符。
    for (row, bits) in [120u16, 204, 390, 390, 390, 12, 24, 48, 48, 48, 0, 48, 48]
        .into_iter()
        .enumerate()
    {
        for column in 0..10 {
            let ink = first.pixel(76 + column, 515 + row)? == [32, 47, 42];
            if ink != (bits & (1 << (9 - column)) != 0) {
                return Err(bad("T16 filename placeholder glyph"));
            }
        }
    }
    Ok(())
}
