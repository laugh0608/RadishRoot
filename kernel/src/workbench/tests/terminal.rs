//! 通过 UART 字节和工作台事件提交；两个终端使用同一文件服务。
use super::*;
use crate::shell::input::{Action, Input, InputError};
use alloc::format;

fn serial_submit<B: Backend>(
    input: &mut Input,
    shell: &mut Shell,
    files: &mut FileService<B>,
    line: &str,
) -> Option<shell::Reply<'static>> {
    let mut reply = None;
    for byte in line.bytes().chain(*b"\r\n") {
        if let Action::Submitted(line) = input.receive(byte, shell.history()) {
            assert!(reply.is_none(), "CRLF submitted twice");
            reply = Some(shell.execute(&line, files).unwrap());
        }
    }
    reply
}

fn full_line(session: char, number: usize) -> String {
    let prefix = format!("{session}-{number:03} ");
    format!("{prefix}{}界", "x".repeat(4096 - prefix.len() - 3))
}

#[test]
fn both_sessions_retain_100_full_lines_and_evict_only_their_own_oldest() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let (mut uart, mut serial) = (Input::new(), Shell::new());
    let mut gui = view();
    gui.execute_pending(&mut files);
    let operations = files.operations.iter().count();
    let verify = |shell: &Shell, session, first: usize| {
        let history = shell.history();
        assert_eq!(
            (history.len(), history.evicted()),
            (100, (first - 1) as u64)
        );
        for index in 0..100 {
            let number = first + index;
            let expected = full_line(session, number);
            assert_eq!(history.get(index), Some((number as u64, expected.as_str())));
        }
        assert_eq!(history.get(100), None);
    };
    for number in 1..=100 {
        let reply =
            serial_submit(&mut uart, &mut serial, &mut files, &full_line('S', number)).unwrap();
        assert_eq!(reply.command_id, number as u64);
        assert!(matches!(
            reply.result,
            Err(shell::Error::Parse(
                shell::parser::ParseError::UnknownCommand
            ))
        ));
        command(&mut gui, &mut files, &full_line('G', number));
    }
    verify(&serial, 'S', 1);
    verify(&gui.shell, 'G', 1);
    serial_submit(&mut uart, &mut serial, &mut files, &full_line('S', 101)).unwrap();
    verify(&serial, 'S', 2);
    verify(&gui.shell, 'G', 1);
    command(&mut gui, &mut files, &full_line('G', 101));
    verify(&serial, 'S', 2);
    verify(&gui.shell, 'G', 2);
    assert_eq!(files.operations.iter().count(), operations);
    // 重复上翻停在仍保留的最旧行；另一个终端的草稿和选择独立。
    for b in "串口草稿".bytes() {
        uart.receive(b, serial.history());
    }
    for c in "图形草稿".chars() {
        gui.event(Event::Text(c));
    }
    for _ in 0..101 {
        uart.receive(16, serial.history());
        key(&mut gui, KeyCode::ArrowUp);
    }
    assert_eq!(uart.editor.text(), full_line('S', 2));
    assert_eq!(gui.editor.text(), full_line('G', 2));
    for _ in 0..100 {
        uart.receive(14, serial.history());
    }
    assert_eq!(uart.editor.text(), "串口草稿");
    assert_eq!(gui.editor.text(), full_line('G', 2));
    for _ in 0..100 {
        key(&mut gui, KeyCode::ArrowDown);
    }
    assert_eq!(gui.editor.text(), "图形草稿");
}

#[test]
fn multibyte_limits_discard_the_whole_command_then_resume_on_both_inputs() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let (mut uart, mut serial) = (Input::new(), Shell::new());
    let mut gui = view();
    gui.execute_pending(&mut files);
    let ops = files.operations.iter().count();
    for whitespace in ["", "   ", "　"] {
        assert!(serial_submit(&mut uart, &mut serial, &mut files, whitespace).is_none());
        for c in whitespace.chars() {
            gui.event(Event::Text(c));
        }
        key(&mut gui, KeyCode::Return);
        assert!(!gui.pending());
    }
    for (id, size) in [(1, 4095), (2, 4096)] {
        let line = format!("{}界", "x".repeat(size - 3));
        assert_eq!(
            serial_submit(&mut uart, &mut serial, &mut files, &line)
                .unwrap()
                .command_id,
            id
        );
        command(&mut gui, &mut files, &line);
        for shell in [&serial, &gui.shell] {
            assert_eq!(
                shell.history().get(id as usize - 1),
                Some((id, line.as_str()))
            );
        }
    }
    // 合法的写入前缀占 4094 字节。完整标量需要 3 字节，不能提交前缀或后缀。
    let prefix = "write forbidden x";
    let line = format!("{prefix}{}", " ".repeat(4094 - prefix.len()));
    for b in line.bytes() {
        uart.receive(b, serial.history());
    }
    for c in line.chars() {
        gui.event(Event::Text(c));
    }
    for &byte in &"界".as_bytes()[..2] {
        assert!(matches!(uart.receive(byte, serial.history()), Action::None));
    }
    assert!(matches!(
        uart.receive("界".as_bytes()[2], serial.history()),
        Action::Rejected(InputError::Capacity)
    ));
    gui.event(Event::Text('界'));
    assert_eq!(gui.notice, Notice::InputFull);
    assert_eq!(
        (uart.editor.text(), gui.editor.text()),
        (line.as_str(), line.as_str())
    );
    assert!(serial_submit(&mut uart, &mut serial, &mut files, "help").is_none());
    for c in "help".chars() {
        gui.event(Event::Text(c));
    }
    key(&mut gui, KeyCode::Return);
    assert!(!gui.pending());
    assert!(gui.editor.text().is_empty() && uart.editor.text().is_empty());
    for _ in 0..2 {
        assert!(matches!(
            serial_submit(&mut uart, &mut serial, &mut files, " help ")
                .unwrap()
                .result,
            Ok(shell::Output::Help)
        ));
        command(&mut gui, &mut files, " help ");
    }
    for shell in [&serial, &gui.shell] {
        assert_eq!(shell.history().len(), 4);
        assert_eq!(shell.history().get(2), Some((3, " help ")));
        assert_eq!(shell.history().get(3), Some((4, " help ")));
    }
    assert_eq!(ops, files.operations.iter().count());
}

#[test]
fn file_actions_skip_input_history_and_path_fields_keep_their_own_limit() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("note.txt", b"note")]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut gui = view();
    gui.execute_pending(&mut files);
    command(&mut gui, &mut files, " help  ");
    gui.activate(Focus::PreviewFile);
    gui.execute_pending(&mut files);
    assert_eq!(gui.details.as_ref().unwrap().command_id, 2);
    gui.activate(Focus::CloseDetails);
    gui.activate(Focus::FileDetails);
    gui.execute_pending(&mut files);
    assert_eq!(gui.details.as_ref().unwrap().command_id, 3);
    gui.activate(Focus::CloseDetails);
    let operations = files.operations.iter().count();
    for focus in [Focus::FilePath, Focus::DialogInput] {
        if focus == Focus::DialogInput {
            gui.activate(Focus::NewDirectory);
        } else {
            gui.focus_control(focus);
        }
        assert_eq!(gui.focus, focus);
        let used = gui.path_editor.text().len();
        for _ in used..1024 {
            gui.event(Event::Text('x'));
        }
        assert_eq!(gui.path_editor.text().len(), 1024);
        gui.event(Event::Text('界'));
        assert_eq!(gui.notice, Notice::InputFull);
        key(&mut gui, KeyCode::Return);
        assert!(!gui.pending());
    }
    gui.close_dialog();
    assert_eq!(files.operations.iter().count(), operations);
    assert_eq!(gui.shell.history().len(), 1);
    let line = "cat 'missing name' ";
    command(&mut gui, &mut files, line);
    let reply = &gui.results.back().unwrap().reply;
    assert!(matches!(
        reply.result,
        Err(shell::Error::Service(SystemError {
            code: Code::NotFound,
            ..
        }))
    ));
    assert_eq!(reply.command_id, 4);
    assert_eq!(gui.shell.history().get(0), Some((1, " help  ")));
    assert_eq!(gui.shell.history().get(1), Some((4, line)));
    key(&mut gui, KeyCode::ArrowUp);
    gui.event(Event::Text(' '));
    assert_eq!(gui.shell.history().get(1), Some((4, line)));
    key(&mut gui, KeyCode::Return);
    gui.execute_pending(&mut files);
    assert_eq!(
        gui.shell.history().get(2),
        Some((5, "cat 'missing name'  "))
    );
}
