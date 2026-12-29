mod capacity;
mod failure;
mod file_sync;
mod host;
mod readonly;
mod rejection;
mod rejection_host;
mod scenario;
mod startup;

use super::*;

fn read_report(files: &mut FileService<impl Backend>) -> String {
    let read = files
        .execute(
            &Path::root(),
            Request::Read {
                path: "diagnostics report.json",
                offset: 0,
                limit: services::MAX_BYTES,
                reference: None,
            },
        )
        .unwrap();
    let Ok(Output::Read {
        bytes, eof: true, ..
    }) = read.result
    else {
        panic!("diagnostic export was not fully readable");
    };
    String::from_utf8(bytes).unwrap()
}

#[test]
fn diagnostic_preview_shows_the_resolved_target_above_the_editable_input() {
    let preview = |width, height, raw: &str| {
        let g = Geometry::new(width, height).unwrap();
        let mut v = View::new(g);
        v.pending = None;
        v.terminal = false;
        v.activate(Focus::DiagnosticExport);
        for ch in raw.chars() {
            v.event(Event::Text(ch));
        }
        let layout = Layout::new(&v);
        let (_, input) = layout
            .controls
            .iter()
            .find(|(f, _)| *f == Focus::DialogInput)
            .unwrap();
        let mut pixels = vec![0; g.pixels()];
        v.render(&mut Surface::new(g, &mut pixels).unwrap());
        pixels.truncate(input.top_left.y as usize * g.width() as usize);
        pixels
    };
    for (width, height) in [(320, 240), (1024, 768)] {
        let relative = preview(width, height, "logs/../my file.json");
        assert!(relative == preview(width, height, "/data/my file.json"));
        assert!(relative != preview(width, height, "/data/my copy.json"));
    }
    // 标准几何下接近路径上限时，首尾的差异都应在编辑框上方可见。
    let middle = "a".repeat(250);
    let long = |first, last| {
        preview(
            1024,
            768,
            &format!("/data/{first}{middle}/{middle}/{middle}/{middle}{last}"),
        )
    };
    let original = long('a', 'a');
    assert!(original != long('b', 'a'));
    assert!(original != long('a', 'b'));
}

#[test]
fn diagnostic_export_is_discoverable_and_requires_explicit_overwrite_confirmation() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);

    assert!(v.visible(Focus::DiagnosticExport));
    v.focus = Focus::NewDirectory;
    key(&mut v, KeyCode::Tab);
    assert_eq!(v.focus, Focus::DiagnosticExport);
    let before = files.operations.iter().count();
    click(&mut v, Focus::DiagnosticExport, 0);
    assert_eq!(v.focus, Focus::DialogInput);
    assert_eq!(files.operations.iter().count(), before);
    for c in "../outside.json".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    assert!(matches!(v.dialog, Some(FileDialog::DiagnosticExport)));
    assert_eq!(v.notice, Notice::InputInvalid);
    assert_eq!(files.operations.iter().count(), before);
    click(&mut v, Focus::DialogCancel, 0);

    click(&mut v, Focus::DiagnosticExport, 0);
    for c in "diagnostics report.json".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    assert!(v.pending());
    let id = v
        .execute_pending_with_reply(&mut files, |reply| reply.operation_id.unwrap())
        .unwrap();
    settle(&mut v, &mut files);
    assert!(v.dialog.is_none());
    assert_eq!(
        v.results.back().unwrap().line,
        "diagnose export \"/data/diagnostics report.json\""
    );
    assert!(matches!(
        v.results.back().unwrap().reply.result,
        Ok(shell::Output::Created(_))
    ));
    assert_eq!(v.results.back().unwrap().reply.operation_id, Some(id));

    let json = read_report(&mut files);
    assert!(json.contains("radishroot.diagnostic"));
    assert!(json.contains(r#""focus_operation_id":null"#));
    assert_eq!(v.file_detail_operation(), Some(id));
    assert!(json.contains(&format!(r#""export_operation_id":"{id}""#)));

    click(&mut v, Focus::DiagnosticExport, 0);
    for c in "diagnostics report.json".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    assert!(matches!(
        &v.dialog,
        Some(FileDialog::DiagnosticOverwrite { path }) if path.as_str() == "/data/diagnostics report.json"
    ));
    let generation = files.generation();
    let next = files.next_operation_id();
    assert_eq!(v.focus, Focus::DialogCancel);
    assert!(matches!(
        &v.results.back().unwrap().reply.result,
        Err(shell::Error::Service(SystemError {
            code: Code::AlreadyExists,
            stage: Stage::Create,
            ..
        }))
    ));
    click(&mut v, Focus::DialogCancel, 0);
    assert!(v.dialog.is_none());
    assert_eq!(v.focus, Focus::Files);
    assert_eq!(
        v.file_detail_operation(),
        v.results.back().unwrap().reply.operation_id
    );
    assert_eq!(files.generation(), generation);
    assert_eq!(files.next_operation_id(), next);
    assert!(!v.pending());
    assert_eq!(read_report(&mut files), json);

    click(&mut v, Focus::DiagnosticExport, 0);
    for c in "diagnostics report.json".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    assert!(matches!(
        &v.dialog,
        Some(FileDialog::DiagnosticOverwrite { path }) if path.as_str() == "/data/diagnostics report.json"
    ));
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    settle(&mut v, &mut files);
    assert!(v.dialog.is_none());
    assert!(matches!(
        v.results.back().unwrap().reply.result,
        Ok(shell::Output::Overwritten(_))
    ));
    assert_eq!(
        v.shell.history().get(3),
        Some((
            4,
            r#"diagnose export --overwrite "/data/diagnostics report.json""#
        ))
    );
    let overwrite_id = v.results.back().unwrap().reply.operation_id.unwrap();
    assert_ne!(overwrite_id, id);
    assert_eq!(v.file_detail_operation(), Some(overwrite_id));
    assert_eq!(
        files.operation(overwrite_id).unwrap().request_kind,
        RequestKind::OverwriteText
    );
    assert!(
        read_report(&mut files).contains(&format!(r#""export_operation_id":"{overwrite_id}""#))
    );
}

#[test]
fn diagnostic_empty_root_invalid_and_reset_do_not_submit_or_consume_an_identity() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    let next = files.next_operation_id();
    for raw in ["", "  ", "/data", ".", "bad:name", "../outside", "a//b"] {
        click(&mut v, Focus::DiagnosticExport, 0);
        for ch in raw.chars() {
            v.event(Event::Text(ch));
        }
        key(&mut v, KeyCode::Return);
        assert_eq!(v.notice, Notice::InputInvalid, "{raw}");
        assert_eq!(v.focus, Focus::DialogInput);
        assert!(!v.pending());
        key(&mut v, KeyCode::Escape);
    }
    click(&mut v, Focus::DiagnosticExport, 0);
    v.event(Event::Text('x'));
    key(&mut v, KeyCode::Return);
    assert!(v.pending());
    v.event(Event::InputReset);
    assert!(!v.pending());
    v.execute_pending(&mut files);
    assert!(v.shell.history().is_empty());
    assert!(v.results.is_empty());
    assert_eq!(files.next_operation_id(), next);
}

#[test]
fn diagnostic_uses_the_file_pane_path_and_only_prompts_for_file_pane_conflicts() {
    let (mut disk, layout) = with_directories(&["My logs"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    click(&mut v, Focus::OpenDirectory, 0);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/My logs");
    assert!(v.shell.directory().is_root());
    v.focus = Focus::NewDirectory;
    key(&mut v, KeyCode::Tab);
    key(&mut v, KeyCode::Return);
    for c in "./test $1.json".chars() {
        v.event(Event::Text(c));
    }
    let target = v.diagnostic_target().unwrap();
    assert_eq!(target.as_str(), "/data/My logs/test $1.json");
    key(&mut v, KeyCode::Return);
    assert!(matches!(
        &v.pending,
        Some(Intent::Command(Submission::DiagnosticExport { path, overwrite: false })) if path == &target
    ));
    let id = v
        .execute_pending_with_reply(&mut files, |reply| reply.operation_id.unwrap())
        .unwrap();
    settle(&mut v, &mut files);
    let display = r#"diagnose export "/data/My logs/test $1.json""#;
    assert_eq!(v.shell.history().get(0), Some((1, display)));
    let record = files.operation(id).unwrap();
    assert_eq!(record.target.as_ref(), Some(&target));
    assert_eq!(record.status, Status::Succeeded);
    assert!(record.partial_effect.persistence_confirmed);
    command(&mut v, &mut files, display);
    assert!(v.dialog.is_none());
    let conflict = &v.results.back().unwrap().reply;
    assert_eq!(conflict.command_id, 2);
    assert_ne!(conflict.operation_id, Some(id));
    assert!(matches!(
        &conflict.result,
        Err(shell::Error::Service(SystemError {
            code: Code::AlreadyExists,
            stage: Stage::Create,
            ..
        }))
    ));
    command(&mut v, &mut files, &format!("explain {id}"));
    assert!(matches!(
        &v.results.back().unwrap().reply.result,
        Ok(shell::Output::Explanation { record, .. }) if record.id == id && record.target.as_ref() == Some(&target)
    ));
    assert_eq!(v.results[0].reply.operation_id, Some(id));
}

#[test]
fn diagnostic_service_failures_retain_the_operation_stage_and_persistence_state() {
    for (code, stage) in [
        (Code::ReadOnly, Stage::Validate),
        (Code::Io, Stage::FileSync),
    ] {
        let (mut disk, mut layout) = formatted();
        layout.data_readonly = code == Code::ReadOnly;
        let mut backend = FatBackend::new(&mut disk, layout);
        if stage == Stage::FileSync {
            backend.inject(stage);
        }
        let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
        let mut v = view();
        v.execute_pending(&mut files);
        let id = files.next_operation_id().unwrap();
        click(&mut v, Focus::DiagnosticExport, 0);
        for ch in "/data/fail.json".chars() {
            v.event(Event::Text(ch));
        }
        key(&mut v, KeyCode::Return);
        v.execute_pending(&mut files);
        settle(&mut v, &mut files);
        assert!(v.dialog.is_none());
        let reply = &v.results.back().unwrap().reply;
        assert_eq!(reply.operation_id, Some(id));
        let Err(shell::Error::Service(error)) = &reply.result else {
            panic!("missing diagnostic failure");
        };
        assert_eq!((error.code, error.stage), (code, stage));
        assert!(!error.partial_effect.persistence_confirmed);
        let record = files.operation(id).unwrap();
        assert_eq!((record.status, record.stage), (Status::Failed, stage));
        assert_eq!(record.partial_effect, error.partial_effect);
        assert!(
            v.output_text()
                .lines
                .join("\n")
                .contains(&format!("FAILED {code:?} at {stage:?}"))
        );
        if stage == Stage::FileSync {
            click(&mut v, Focus::DiagnosticExport, 0);
            v.event(Event::Text('a'));
            key(&mut v, KeyCode::Return);
            v.execute_pending(&mut files);
            assert!(matches!(
                &v.results.back().unwrap().reply.result,
                Err(shell::Error::Service(SystemError {
                    code: Code::Offline,
                    stage: Stage::Validate,
                    ..
                }))
            ));
            assert!(v.dialog.is_none());
            assert_eq!(v.results[0].reply.operation_id, Some(id));
        }
    }
}

#[test]
fn oversized_diagnostic_keeps_command_history_without_allocating_a_write() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    for _ in 0..257 {
        let request = Request::CreateText {
            path: "../invalid",
            text: "",
        };
        assert!(
            files
                .execute(&Path::root(), request)
                .unwrap()
                .result
                .is_err()
        );
    }
    let next = files.next_operation_id();
    click(&mut v, Focus::DiagnosticExport, 0);
    for ch in "report.json".chars() {
        v.event(Event::Text(ch));
    }
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    let reply = &v.results.back().unwrap().reply;
    assert_eq!(reply.operation_id, None);
    assert!(matches!(
        reply.result,
        Err(shell::Error::ResourceLimit { .. })
    ));
    assert_eq!(files.next_operation_id(), next);
    assert!(v.dialog.is_none());
    assert_eq!(v.file_detail_operation(), None);
    assert!(
        !Layout::new(&v)
            .controls
            .iter()
            .any(|(focus, _)| *focus == Focus::FileDetails)
    );
    assert!(
        v.output_text()
            .lines
            .join("\n")
            .contains("FAILED ResourceLimit. Results evicted: 0")
    );
    assert_eq!(
        v.shell.history().get(0),
        Some((reply.command_id, r#"diagnose export "/data/report.json""#))
    );
    // 同一份已超限的历史应先校验关注操作，区分淘汰、从未分配和采样失败。
    let evicted = files.operations.evicted;
    assert!(evicted > 0);
    let next_id = next.unwrap();
    for (sequence, expected, message) in [
        (
            1,
            shell::Error::OperationEvicted { evicted },
            "Operation record evicted.",
        ),
        (
            next_id.sequence,
            shell::Error::OperationUnavailable { evicted },
            "Operation ID does not exist",
        ),
        (
            next_id.sequence - 1,
            shell::Error::ResourceLimit { evicted_results: 0 },
            "FAILED ResourceLimit.",
        ),
    ] {
        let focus = OperationId {
            sequence,
            ..next_id
        };
        let line = format!("diagnose export focus.json {focus}");
        command(&mut v, &mut files, &line);
        let reply = &v.results.back().unwrap().reply;
        assert_eq!(reply.result.as_ref().err(), Some(&expected));
        assert!(reply.operation_id.is_none() && v.dialog.is_none());
        assert_eq!(files.next_operation_id(), next);
        assert_eq!(
            v.shell.history().get(v.results.len() - 1),
            Some((reply.command_id, line.as_str()))
        );
        assert!(v.output_text().lines.join("\n").contains(message));
        assert_eq!(v.file_detail_operation(), None);
    }
}
