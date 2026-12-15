//! 工作台命令、文件服务和输入事件使用生产入口，显示投影与原始回复分别核对。
use super::*;

#[test]
fn directory_table_preserves_numeric_sizes_null_and_original_names() {
    let (mut disk, layout) = with_directories(&["docs"]);
    let spaced = "a b";
    let long = "long name with 中文 and a final suffix.txt";
    seed_files(
        &mut disk,
        &layout,
        &[("empty", b""), (spaced, b"0123456789"), (long, b"x")],
    );
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut view = view();
    settle(&mut view, &mut files);
    command(&mut view, &mut files, "ls");
    let reply = &view.results.back().unwrap().reply;
    let Ok(shell::Output::Files(page)) = &reply.result else {
        panic!("directory page")
    };
    let display = view.output_text();
    assert!(!display.truncated && display.missing_glyphs);
    let header = display
        .lines
        .iter()
        .find(|l| l.starts_with("Name"))
        .unwrap();
    let kind = header.find("Kind").unwrap();
    let bytes = header.find("Bytes").unwrap();
    let path = header.find("Path").unwrap();
    let mut wire = String::new();
    shell::render::reply(&mut wire, reply).unwrap();
    for (name, size, expected_kind, label, json) in [
        ("docs", None, "Directory", "-", "null"),
        ("empty", Some(0u64), "File", "0", "0"),
        (spaced, Some(10u64), "File", "10", "10"),
    ] {
        let entry = page.entries.iter().find(|e| e.name == name).unwrap();
        assert_eq!(entry.size_bytes, size);
        let line = display.lines.iter().find(|s| s.starts_with(name)).unwrap();
        assert_eq!(line[..kind].trim_end(), name);
        assert_eq!(line[kind..bytes].trim(), expected_kind);
        assert_eq!(line[bytes..path].trim(), label);
        assert_eq!(&line[path..], format!("/data/{name}"));
        assert!(wire.contains(&format!(
            r#""name":"{name}","kind":"{expected_kind}","size_bytes":{json},"#
        )));
    }
    let tail = display
        .lines
        .iter()
        .position(|s| s.starts_with("long name"))
        .unwrap();
    // 拼回换行后的名称列，验证缺字只影响字形。
    let mut name = String::new();
    for line in &display.lines[tail..] {
        if !name.is_empty() && line.get(kind..bytes).is_some_and(|s| !s.trim().is_empty()) {
            break;
        }
        name.push_str(line.get(..kind - 2).unwrap_or(line));
    }
    assert_eq!(name.trim_end(), "long name with ?? and a final suffix.txt");
    assert!(wire.contains(long));
}

#[test]
fn help_operations_and_details_render_their_typed_fields() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    click(&mut v, Focus::Panels, 0);
    command(&mut v, &mut files, "help");
    let help = v.output_text();
    assert!(help.lines.iter().any(|l| {
        l.split_whitespace()
            .eq(["Name", "Modifies", "Result", "Usage"])
    }));
    assert!(help.lines.iter().any(|l| l.split_whitespace().eq([
        "pwd",
        "false",
        "directory",
        "pwd"
    ])));
    assert!(
        help.lines
            .iter()
            .any(|l| l.starts_with("write ") && l.split_whitespace().nth(1) == Some("true"))
    );

    command(&mut v, &mut files, "write a abcdefghij");
    let id = v.results.back().unwrap().reply.operation_id.unwrap();
    settle(&mut v, &mut files);
    command(&mut v, &mut files, "operations");
    let output = v.output_text();
    let sequence = format!("{}", id.sequence);
    assert!(
        output
            .lines
            .iter()
            .any(|l| l == "Boot 01010101010101010101010101010101")
    );
    assert!(output.lines.iter().any(|l| {
        l.split_whitespace()
            .eq(["Seq", "Request", "Stage", "Status", "Written", "Target"])
    }));
    assert!(output.lines.iter().any(|l| l.split_whitespace().eq([
        &sequence,
        "CreateText",
        "Complete",
        "Succeeded",
        "10",
        "/data/a"
    ])));

    command(
        &mut v,
        &mut files,
        &format!("explain 01010101010101010101010101010101:{sequence}"),
    );
    let reply = &v.results.back().unwrap().reply;
    let Ok(shell::Output::Explanation { record, events, .. }) = &reply.result else {
        panic!("operation details")
    };
    assert_eq!(record.id, id);
    assert_eq!(record.partial_effect.written_bytes, 10);
    let last = events.last().unwrap();
    let mut detail = Text::new(100);
    describe(&mut detail, reply);
    assert!(
        detail
            .lines
            .iter()
            .any(|l| l.split_whitespace().eq(["Seq", "Stage", "Status"]))
    );
    assert!(detail.lines.last().unwrap().split_whitespace().eq([
        format!("{}", last.seq).as_str(),
        "Complete",
        "Succeeded"
    ]));
}

#[test]
fn page_keys_and_scroll_buttons_keep_input_and_recalled_draft_editable() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    for _ in 0..75 {
        command(&mut v, &mut files, "pwd");
    }
    command(&mut v, &mut files, "history");
    let page = Layout::new(&v).output_rows();
    let last = v.output_text().last_row() + 1 - page;
    assert!(last > 2 * page && !v.output_text().truncated);
    let selected = v.selected;
    for c in "甲乙".chars() {
        v.event(Event::Text(c));
    }
    key(&mut v, KeyCode::ArrowLeft);
    key(&mut v, KeyCode::ArrowUp);
    assert_eq!(v.editor.text(), "history");
    key(&mut v, KeyCode::PageDown);
    assert_eq!((v.output_scroll, v.focus), (page, Focus::Input));
    key(&mut v, KeyCode::PageDown);
    key(&mut v, KeyCode::PageUp);
    assert_eq!(v.output_scroll, page);
    // 按下后移出再释放应取消滚动，草稿仍能通过历史导航取回。
    let down = Layout::new(&v)
        .controls
        .into_iter()
        .find(|(f, _)| *f == Focus::OutputDown)
        .unwrap()
        .1;
    let delta = down.top_left + Point::new(2, 2) - v.pointer;
    v.event(Event::PointerMove {
        dx: delta.x as i16,
        dy: delta.y as i16,
    });
    v.event(Event::PointerButton { down: true });
    assert_eq!(v.focus, Focus::Input);
    v.event(Event::PointerMove { dx: 0, dy: -30 });
    v.event(Event::PointerButton { down: false });
    assert_eq!(v.output_scroll, page);
    click(&mut v, Focus::OutputDown, 0);
    assert_eq!((v.output_scroll, v.focus), (page + 5, Focus::Input));
    click(&mut v, Focus::OutputUp, 0);
    assert_eq!((v.output_scroll, v.focus), (page, Focus::Input));
    for _ in 0..FOCUS.len() {
        key(&mut v, KeyCode::Tab);
        if v.focus == Focus::OutputDown {
            break;
        }
    }
    assert_eq!(v.focus, Focus::OutputDown);
    key(&mut v, KeyCode::Return);
    assert_eq!((v.output_scroll, v.focus), (page + 5, Focus::Input));
    for _ in 0..6 {
        key(&mut v, KeyCode::PageDown);
    }
    assert_eq!(v.output_scroll, last);
    assert!(
        v.output_text()
            .lines
            .last()
            .unwrap()
            .ends_with("76  history")
    );
    for _ in 0..6 {
        key(&mut v, KeyCode::PageUp);
    }
    assert_eq!((v.output_scroll, v.selected), (0, selected));
    key(&mut v, KeyCode::ArrowDown);
    assert_eq!((v.editor.text(), v.editor.cursor()), ("甲乙", "甲".len()));
    v.event(Event::Text('x'));
    assert_eq!(v.editor.text(), "甲x乙");
    assert_eq!(v.shell.history().len(), 76);
    for code in [KeyCode::PageUp, KeyCode::PageDown] {
        for phase in [Phase::Press, Phase::Repeat, Phase::Release] {
            let event = Event::Key {
                code,
                phase,
                modifiers: Modifiers::default(),
            };
            let mut step = String::new();
            replay::write_event(&mut step, event).unwrap();
            assert_eq!(replay::parse(&step), Some(event));
        }
    }
}

#[test]
fn display_limits_allow_exactly_512_rows_or_64_kib_before_warning() {
    let mut rows = Text::bounded_window(8, 510, 2);
    rows.write_str(&"r\n".repeat(511)).unwrap();
    rows.write_char('z').unwrap();
    assert_eq!(rows.lines, ["r", "z"]);
    assert!(!rows.truncated);
    rows.write_str("\nremaining").unwrap();
    assert!(
        rows.output_status(510, 0)
            .starts_with("Truncated: 512 rows")
    );
    assert_eq!(rows.lines, ["r", "z"]);

    let mut bytes = Text::bounded_window(1024, 63, 1);
    for _ in 0..63 {
        writeln!(bytes, "{}", "x".repeat(1023)).unwrap();
    }
    bytes.write_str(&"y".repeat(1024)).unwrap();
    assert!(!bytes.truncated);
    bytes.write_char('z').unwrap();
    assert!(bytes.output_status(63, 0).starts_with("Truncated: 64 KiB"));
    assert_eq!(bytes.lines, ["y".repeat(1024)]);
}
