//! 从两种终端提交同一命令，核对结构化回复及清屏前后的业务状态。
use super::*;
use crate::shell::input::{Action, Input};
use alloc::format;

fn json(reply: &shell::Reply) -> String {
    let mut output = String::new();
    shell::render::reply(&mut output, reply).unwrap();
    output
}

fn frame(id: u64, output: &str) -> String {
    format!(
        r#"{{"schema":"radishroot.command.v1","command_id":{id},"operation_id":null,"ok":true,"output":{output}}}"#
    )
}

fn uart<B: Backend>(
    input: &mut Input,
    shell: &mut Shell,
    files: &mut FileService<B>,
    line: &str,
) -> String {
    let mut frames = Vec::new();
    for byte in line.bytes().chain(*b"\r\n") {
        if let Action::Submitted(line) = input.receive(byte, shell.history()) {
            let reply = shell.execute_borrowed(&line, files).unwrap();
            frames.push(json(&reply));
        }
    }
    assert_eq!(frames.len(), 1);
    frames.pop().unwrap()
}

fn gui<B: Backend>(view: &mut View, files: &mut FileService<B>, line: &str) -> String {
    click(view, Focus::Input, 0);
    for ch in line.chars() {
        view.event(Event::Text(ch));
    }
    key(view, KeyCode::Return);
    let frame = view
        .execute_pending_with_reply(files, json)
        .expect("command reply");
    assert!(
        view.execute_pending_with_reply(files, json).is_none(),
        "duplicate reply"
    );
    frame
}

#[test]
fn snapshots_include_the_command_and_survive_later_input_until_clear() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let (mut input, mut serial) = (Input::new(), Shell::new());
    let mut view = view();
    view.execute_pending(&mut files);
    let operations = files.operations.iter().count();
    let first = frame(
        1,
        r#"{"kind":"history","evicted":0,"entries":[{"command_id":1,"line":"history"}]}"#,
    );
    assert_eq!(gui(&mut view, &mut files, "history"), first);
    assert_eq!(uart(&mut input, &mut serial, &mut files, "history"), first);

    let original = r#"  unknown "界" \path  "#;
    gui(&mut view, &mut files, original);
    uart(&mut input, &mut serial, &mut files, original);
    let later = frame(
        3,
        r#"{"kind":"history","evicted":0,"entries":[{"command_id":1,"line":"history"},{"command_id":2,"line":"  unknown \"界\" \\path  "},{"command_id":3,"line":"history"}]}"#,
    );
    assert_eq!(gui(&mut view, &mut files, "history"), later);
    assert_eq!(uart(&mut input, &mut serial, &mut files, "history"), later);
    assert_eq!(json(&view.results[0].reply), first);

    for (id, line) in [(4, "history extra"), (5, "clear extra")] {
        let error = format!(
            r#"{{"schema":"radishroot.command.v1","command_id":{id},"operation_id":null,"ok":false,"error":{{"kind":"parse","code":"Arguments"}}}}"#
        );
        assert_eq!(gui(&mut view, &mut files, line), error);
        assert_eq!(uart(&mut input, &mut serial, &mut files, line), error);
    }
    assert_eq!(view.results.len(), 5);
    assert_eq!(json(&view.results[0].reply), first);
    assert_eq!(json(&view.results[2].reply), later);
    for id in 6..=7 {
        assert_eq!(
            gui(&mut view, &mut files, "clear"),
            frame(id, r#"{"kind":"cleared"}"#)
        );
        assert!(view.results.is_empty());
        assert!(view.output_text().lines.iter().all(String::is_empty));
        assert_eq!(
            (view.selected, view.output_scroll, view.evicted, view.focus),
            (0, 0, 0, Focus::Input)
        );
    }
    key(&mut view, KeyCode::ArrowUp);
    assert_eq!(view.editor.text(), "clear");
    key(&mut view, KeyCode::Escape);
    assert_eq!(serial.history().len(), 5);
    for id in 6..=7 {
        assert_eq!(
            uart(&mut input, &mut serial, &mut files, "clear"),
            frame(id, r#"{"kind":"cleared"}"#)
        );
    }
    input.receive(16, serial.history());
    assert_eq!(input.editor.text(), "clear");
    input.cancel();
    let entries = [
        "history",
        original,
        "history",
        "history extra",
        "clear extra",
        "clear",
        "clear",
        "history",
    ];
    let after_clear = gui(&mut view, &mut files, "history");
    assert_eq!(
        uart(&mut input, &mut serial, &mut files, "history"),
        after_clear
    );
    let Ok(shell::Output::History(rows)) = &view.results[0].reply.result else {
        panic!("history result");
    };
    assert!(
        rows.entries().eq(entries
            .into_iter()
            .enumerate()
            .map(|(i, line)| (i as u64 + 1, line)))
    );
    assert_eq!(
        (files.operations.iter().count(), files.generation()),
        (operations, 0)
    );
}

#[test]
fn retained_snapshot_keeps_the_original_row_after_its_input_slot_is_reused() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut view = view();
    view.execute_pending(&mut files);
    command(&mut view, &mut files, "  pwd  ");
    for _ in 0..98 {
        command(&mut view, &mut files, "help");
    }
    command(&mut view, &mut files, "history");
    command(&mut view, &mut files, "history");
    view.activate(Focus::PreviousResult);
    let old = &view.results[view.selected].reply;
    let Ok(shell::Output::History(rows)) = &old.result else {
        panic!("retained snapshot");
    };
    assert_eq!(rows.evicted(), 0);
    assert_eq!(rows.entries().next(), Some((1, "  pwd  ")));
    assert_eq!(rows.entries().last(), Some((100, "history")));
    assert!(
        view.output_text()
            .lines
            .iter()
            .any(|s| s.contains("1    pwd  "))
    );
    let Ok(shell::Output::History(new)) = &view.results.back().unwrap().reply.result else {
        panic!("new snapshot");
    };
    assert_eq!(new.evicted(), 1);
    assert_eq!(new.entries().next(), Some((2, "help")));
    assert_eq!(new.entries().last(), Some((101, "history")));
}

#[test]
fn clear_preserves_the_directory_cursor_file_pane_and_original_operation() {
    let (mut disk, layout) = with_directories(&["group"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    for i in 0..201 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("group/f{i:03}.txt"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    let mut view = view();
    view.execute_pending(&mut files);
    let pane_operation = view.list_operation;
    let generation = files.generation();
    let (mut input, mut serial) = (Input::new(), Shell::new());
    uart(&mut input, &mut serial, &mut files, "cd group");
    let first_page = uart(&mut input, &mut serial, &mut files, "ls");
    assert!(first_page.contains(r#""more":true"#));
    let serial_query = files.operations.iter().last().unwrap().id;
    command(&mut view, &mut files, "cd group");
    command(&mut view, &mut files, "ls");
    let reply = &view.results.back().unwrap().reply;
    let original = reply.operation_id.unwrap();
    assert!(
        matches!(&reply.result, Ok(shell::Output::Files(p)) if p.entries.len() == 200 && p.next.is_some())
    );
    view.activate(Focus::Details);
    view.execute_pending(&mut files);
    assert!(
        matches!(&view.details.as_ref().unwrap().result, Ok(shell::Output::Explanation { record, .. }) if record.id == original)
    );
    view.activate(Focus::OutputDown);
    assert!(view.output_scroll > 0);
    let last_operation = files.operations.iter().last().unwrap().id;
    assert_eq!(
        gui(&mut view, &mut files, "clear"),
        frame(4, r#"{"kind":"cleared"}"#)
    );
    assert!(view.details.is_none() && view.results.is_empty());
    assert_eq!(
        (view.focus, view.output_scroll, view.detail_scroll),
        (Focus::Input, 0, 0)
    );
    assert_eq!(
        (
            files.operations.iter().last().unwrap().id,
            files.generation()
        ),
        (last_operation, generation)
    );
    assert_eq!(view.shell.directory().as_str(), "/data/group");
    assert_eq!(view.list_operation, pane_operation);
    assert_eq!(view.page.as_ref().unwrap().directory.as_str(), "/data");

    assert_eq!(
        uart(&mut input, &mut serial, &mut files, "clear"),
        frame(3, r#"{"kind":"cleared"}"#)
    );
    assert_eq!(files.operations.iter().last().unwrap().id, last_operation);
    let tail = uart(&mut input, &mut serial, &mut files, "ls --next");
    assert!(tail.contains(r#""more":false,"entries":[{"name":"f200.txt""#));
    assert_eq!(tail.matches(r#""name":"#).count(), 1);
    let serial_id = format!(
        "{:032x}:{}",
        u128::from_be_bytes(serial_query.boot.0),
        serial_query.sequence
    );
    let detail = uart(
        &mut input,
        &mut serial,
        &mut files,
        &format!("explain {serial_id}"),
    );
    assert!(detail.contains(r#""kind":"explanation""#));
    assert!(detail.contains(&format!(
        r#""record":{{"operation_id":"{serial_id}","request_kind":"List""#
    )));
    command(&mut view, &mut files, "ls --next");
    assert!(
        matches!(&view.results[0].reply.result, Ok(shell::Output::Files(p))
        if p.entries.len() == 1 && p.entries[0].name == "f200.txt" && p.next.is_none())
    );
    let explain = format!(
        "explain {:032x}:{}",
        u128::from_be_bytes(original.boot.0),
        original.sequence
    );
    command(&mut view, &mut files, &explain);
    assert!(
        matches!(&view.results[1].reply.result, Ok(shell::Output::Explanation { record, .. }) if record.id == original && record.status == Status::Succeeded)
    );
    view.activate(Focus::FileDetails);
    view.execute_pending(&mut files);
    let file_detail = view.details.as_ref().unwrap().command_id;
    gui(&mut view, &mut files, "clear");
    assert_eq!(view.details.as_ref().unwrap().command_id, file_detail);
    assert_eq!(
        (view.list_operation, files.generation()),
        (pane_operation, generation)
    );
}

#[test]
fn full_history_snapshots_fit_the_budget_and_only_project_visible_rows() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut view = View::new(Geometry::new(1600, 768).unwrap());
    view.execute_pending(&mut files);
    let fill = "x".repeat(4093);
    for n in 1..=100 {
        command(&mut view, &mut files, &format!("{n:03}{fill}"));
    }
    let long_history = format!("history{}", " ".repeat(4089));
    command(&mut view, &mut files, &long_history);
    let reply = &view.results.back().unwrap().reply;
    let Ok(shell::Output::History(rows)) = &reply.result else {
        panic!("full history");
    };
    assert_eq!(rows.evicted(), 1);
    assert_eq!(rows.entries().len(), 100);
    for (i, (id, line)) in rows.entries().enumerate() {
        let expected = if id == 101 {
            long_history.clone()
        } else {
            format!("{id:03}{fill}")
        };
        assert_eq!((id, line), ((i + 2) as u64, expected.as_str()));
    }
    assert!((409600..=413696).contains(&rows.allocated_bytes()));
    assert!(
        view.results.capacity() * size_of::<CommandResult>()
            + view
                .results
                .iter()
                .map(results::result_bytes)
                .sum::<usize>()
            <= 512 * 1024
    );
    let text = view.output_text();
    assert!(text.truncated && text.lines.len() <= Layout::new(&view).output_rows());
    assert_eq!(text.last_row(), 511);
    assert!(text.output_status(0, 1).starts_with("Truncated: 512 rows"));
    assert!(json(reply).ends_with(&format!(
        r#"{{"command_id":101,"line":"{long_history}"}}]}}}}"#
    )));
    assert!(warning_in_terminal_footer(&mut view));
    for _ in 0..32 {
        key(&mut view, KeyCode::PageDown);
    }
    let narrow_last_page = view.output_scroll;
    // 同一快照切到单面板后每行较宽，先触及字节限额。
    click(&mut view, Focus::Panels, 0);
    assert!(warning_in_terminal_footer(&mut view));
    let wide = view.output_text();
    let visible = Layout::new(&view).output_rows();
    assert_eq!(view.output_scroll, wide.last_row() + 1 - visible);
    assert!(view.output_scroll < narrow_last_page && wide.lines.len() == visible);
    assert!(
        wide.output_status(view.output_scroll, 1)
            .starts_with("Truncated: 64 KiB")
    );
    let old_count = view.results.len();
    let old_evicted = view.evicted;
    command(&mut view, &mut files, &long_history);
    assert_eq!(
        (view.results.len(), view.evicted),
        (1, old_evicted + old_count as u64)
    );

    // 通过实际的 fallible reserve 产生错误，覆盖腾位后分配失败的路径。
    let error = view
        .execute_command(
            Submission::Terminal(String::from("history")),
            &mut files,
            |_| Err(Vec::<u8>::new().try_reserve_exact(usize::MAX).unwrap_err()),
            json,
        )
        .unwrap();
    assert!(error.ends_with(r#""ok":false,"error":{"kind":"ResourceLimit","evicted_results":1}}"#));
    assert_eq!(view.shell.history().get(99), Some((103, "history")));
    assert_eq!(view.results.len(), 1);
    let evicted = view.evicted;
    command(&mut view, &mut files, "clear");
    assert!(view.results.is_empty());
    assert!(!warning_in_terminal_footer(&mut view));
    assert_eq!(view.evicted, evicted);
    command(&mut view, &mut files, "history");
    assert!(
        matches!(&view.results[0].reply.result, Ok(shell::Output::History(rows)) if rows.evicted() == 5 && rows.entries().last() == Some((105, "history")))
    );
}

fn warning_in_terminal_footer(view: &mut View) -> bool {
    let layout = Layout::new(view);
    let geometry = view.geometry;
    let mut pixels = alloc::vec![0; geometry.pixels()];
    view.render(&mut Surface::new(geometry, &mut pixels).unwrap());
    let x = layout.input.top_left.x as usize;
    let y = layout.input.top_left.y as usize + layout.row as usize;
    let warning = crate::surface::rgb(crate::input_view::style::WARNING);
    (y..y + layout.row as usize).any(|row| {
        let start = row * geometry.width() as usize + x;
        pixels[start..start + layout.input.size.width as usize].contains(&warning)
    })
}

#[test]
fn query_preflight_reports_the_same_stage_and_token_on_both_inputs() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let (mut input, mut serial) = (Input::new(), Shell::new());
    let mut view = view();
    settle(&mut view, &mut files);
    let operations = files.operations.iter().count();
    for (i, (line, error)) in [
        ("ls | select name | sort size_bytes", r#"{"kind":"query","stage":3,"code":"UnknownField","token":"size_bytes"}"#),
        (r#"help | sort 'x"y'"#, r#"{"kind":"query","stage":2,"code":"UnknownField","token":"x\"y"}"#),
        ("ls ../bad | sort name", r#"{"kind":"query","stage":1,"code":"InvalidPath","cause":"OutsideVolume","token":"../bad"}"#),
    ].into_iter().enumerate() {
        let expected = format!(r#"{{"schema":"radishroot.command.v1","command_id":{},"operation_id":null,"ok":false,"error":{error}}}"#, i+1);
        assert_eq!(gui(&mut view, &mut files, line), expected);
        assert_eq!(uart(&mut input, &mut serial, &mut files, line), expected);
        if i == 0 {
            let output = view.output_text();
            assert!(output.lines.iter().any(|row| row.contains("Query stage 3")));
            assert!(output.lines.join(" ").contains("size_bytes"));
        }
    }
    let table = frame(
        4,
        r#"{"kind":"table","schema":[{"name":"name","type":"string","nullable":false},{"name":"modifies","type":"bool","nullable":false}],"records":[["sync",true],["reboot",true],["shutdown",true],["write",true],["mkdir",true],["rm",true],["mv",true],["cp",true],["diagnose",true]],"truncated":false}"#,
    );
    let line = "help | where modifies == true | select name,modifies";
    assert_eq!(gui(&mut view, &mut files, line), table);
    assert_eq!(uart(&mut input, &mut serial, &mut files, line), table);
    let output = view.output_text();
    assert!(
        output
            .lines
            .iter()
            .any(|row| row.contains("name") && row.contains("modifies"))
    );
    assert!(
        output
            .lines
            .iter()
            .any(|row| row.contains("sync") && row.contains("true"))
    );
    assert_eq!(view.results.len(), 4);
    assert_eq!(files.operations.iter().count(), operations);
    assert_eq!(files.generation(), 0);
    let pwd = frame(5, r#"{"kind":"directory","path":"/data"}"#);
    assert_eq!(gui(&mut view, &mut files, "pwd"), pwd);
    assert_eq!(uart(&mut input, &mut serial, &mut files, "pwd"), pwd);
}

#[test]
fn file_query_renders_typed_fat_rows_without_changing_the_file_panel() {
    let (mut disk, layout) = with_directories(&["docs"]);
    seed_files(
        &mut disk,
        &layout,
        &[("a.txt", b"12"), ("é.txt", b"0123456789")],
    );
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut view = view();
    settle(&mut view, &mut files);
    click(&mut view, Focus::Files, 1);
    let row = view.file_row;
    let line = "ls | sort size_bytes desc | select name,size_bytes,path";
    let gui = gui(&mut view, &mut files, line);
    let expected = r#""records":[["é.txt",10,"/data/é.txt"],["a.txt",2,"/data/a.txt"],["docs",null,"/data/docs"]],"truncated":false}"#;
    assert!(gui.contains(expected), "{gui}");
    let uart = uart(&mut Input::new(), &mut Shell::new(), &mut files, line);
    assert!(uart.contains(expected), "{uart}");
    let output = view.output_text();
    assert!(output.lines.iter().any(|row| row.contains("size_bytes")));
    assert!(
        output
            .lines
            .iter()
            .any(|row| row.contains("?.txt") && row.contains("10"))
    );
    assert!(output.missing_glyphs);
    assert_eq!(view.file_row, row);
    assert!(view.locate_target().is_none());
    assert_eq!(files.generation(), 0);
}

#[test]
fn query_results_respect_the_workbench_queue_budget_and_input_recovers() {
    use crate::services::tests::QueryDirectory;

    let part = "d".repeat(197);
    let path = format!("/data/{part}/{part}/{part}/{part}d");
    let entries = (0..999)
        .map(|i| RawEntry {
            name: format!("f{i:03}{}", "x".repeat(116)),
            kind: FileKind::File,
            size_bytes: Some(9),
        })
        .collect();
    let mut files = FileService::new(
        QueryDirectory {
            entries,
            fail_at: None,
        },
        BootId([1; 16]),
    )
    .unwrap();
    let mut view = view();
    settle(&mut view, &mut files);

    let fits = format!("ls {path} | where name < 'f400' | select path");
    assert!(gui(&mut view, &mut files, &fits).contains(r#""ok":true,"output":{"kind":"table""#));
    assert!(gui(&mut view, &mut files, &fits).contains(r#""ok":true,"output":{"kind":"table""#));
    assert_eq!((view.results.len(), view.evicted), (1, 1));

    let too_large = format!("ls {path} | select path");
    let encoded = uart(&mut Input::new(), &mut Shell::new(), &mut files, &too_large);
    assert!(encoded.contains(r#""ok":true,"output":{"kind":"table""#));
    let error = gui(&mut view, &mut files, &too_large);
    assert!(error.ends_with(r#""ok":false,"error":{"kind":"ResourceLimit","evicted_results":0}}"#));
    assert_eq!((view.results.len(), view.evicted), (2, 1));
    assert!(view.output_text().lines.join(" ").contains("ResourceLimit"));
    assert_eq!(
        gui(&mut view, &mut files, "pwd"),
        frame(4, r#"{"kind":"directory","path":"/data"}"#)
    );
}

#[test]
fn status_queries_share_system_identity_unknown_memory_and_typed_disk_facts() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut view = view();
    settle(&mut view, &mut files);
    let (mut input, mut serial) = (Input::new(), Shell::new());
    let before = files.operations.iter().count();
    for (line, records) in [
        (
            "inspect system",
            format!(
                r#"[["RadishRoot","{}","{}","host"]]"#,
                env!("CARGO_PKG_VERSION"),
                "01".repeat(16)
            ),
        ),
        (
            "memory | select scope,allocated_bytes",
            String::from(r#"[["usable-frames",null],["heap",null]]"#),
        ),
        (
            "disks | select scope,capacity_bytes,read_only,flush_support,mount_state",
            String::from(r#"[["managed-data-disk",40960000,false,true,null]]"#),
        ),
        (
            "volumes | select mount_state,read_only,failure_operation",
            String::from(r#"[["ready",false,null]]"#),
        ),
    ] {
        let actual = gui(&mut view, &mut files, line);
        assert!(
            actual.contains(&format!("\"records\":{records},\"truncated\":false")),
            "{actual}"
        );
        assert_eq!(actual, uart(&mut input, &mut serial, &mut files, line));
    }
    assert_eq!(files.operations.iter().count(), before);
}
