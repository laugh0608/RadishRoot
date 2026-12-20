mod copy_progress;
mod locate;
mod scrollbar;
mod session_commands;
mod tables;
mod terminal;
use super::*;
use crate::{
    services::{
        fat::FatBackend,
        tests::{formatted, seed_files, with_directories},
    },
    surface::Surface,
};
use alloc::{vec, vec::Vec};
fn key(view: &mut View, code: KeyCode) {
    view.event(Event::Key {
        code,
        phase: Phase::Press,
        modifiers: Modifiers::default(),
    });
    view.event(Event::Key {
        code,
        phase: Phase::Release,
        modifiers: Modifiers::default(),
    });
}
fn command<B: Backend>(view: &mut View, files: &mut FileService<B>, line: &str) {
    view.focus = Focus::Input;
    for c in line.chars() {
        view.event(Event::Text(c));
    }
    key(view, KeyCode::Return);
    assert_eq!(view.notice, Notice::Executing);
    view.execute_pending(files);
}
fn view() -> View {
    View::new(Geometry::new(1024, 768).unwrap())
}
fn settle<B: Backend>(v: &mut View, files: &mut FileService<B>) {
    for _ in 0..130 {
        if !v.pending() {
            return;
        }
        v.execute_pending(files);
    }
    panic!("bounded workbench refresh did not settle");
}

fn click(view: &mut View, control: Focus, row: usize) {
    let layout = Layout::new(view);
    let (_, rect) = layout
        .controls
        .iter()
        .find(|(focus, _)| *focus == control)
        .unwrap();
    let to = rect.top_left + Point::new(2, (row as u32 * layout.row + 2) as i32);
    let delta = to - view.pointer;
    view.event(Event::PointerMove {
        dx: delta.x as i16,
        dy: delta.y as i16,
    });
    view.event(Event::PointerButton { down: true });
    view.event(Event::PointerButton { down: false });
}

#[test]
fn copy_dialog_confirms_existing_target_and_isolates_cancel_and_stale_references() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let root = Path::root();
    for (path, text) in [
        ("source.txt", "copy payload"),
        ("target.txt", "old content"),
    ] {
        files
            .execute(&root, Request::CreateText { path, text })
            .unwrap()
            .result
            .unwrap();
    }
    let mut v = view();
    v.execute_pending(&mut files);
    let copy_to = |view: &mut View, files: &mut FileService<_>, path: &str| {
        click(view, Focus::FilesUp, 0);
        assert_eq!(view.selected_file().unwrap().name, "source.txt");
        click(view, Focus::CopyEntry, 0);
        for c in path.chars() {
            view.event(Event::Text(c));
        }
        key(view, KeyCode::Return);
        settle(view, files);
    };
    copy_to(&mut v, &mut files, "target.txt");
    assert!(
        matches!(&v.dialog, Some(FileDialog::OverwriteCopy {source,target})
        if source.path.as_str() == "/data/source.txt" && target.path.as_str() == "/data/target.txt")
    );
    assert_eq!(v.focus, Focus::DialogCancel);
    let before = files.operations.iter().count();
    click(&mut v, Focus::Input, 0);
    v.event(Event::Text('x'));
    key(&mut v, KeyCode::Return);
    assert!(v.dialog.is_none());
    assert!(v.editor.text().is_empty());
    assert_eq!(files.operations.iter().count(), before);
    assert_eq!(files.generation(), 2);

    copy_to(&mut v, &mut files, "target.txt");
    files
        .execute(
            &root,
            Request::OverwriteText {
                path: "target.txt",
                text: "replaced meanwhile",
            },
        )
        .unwrap()
        .result
        .unwrap();
    v.observe_changes(&files);
    settle(&mut v, &mut files);
    key(&mut v, KeyCode::Tab);
    key(&mut v, KeyCode::Return);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.file_message, Some((Some(_), FileMessage::Failed(shell::Error::Service(e)))) if e.code == Code::StaleReference)
    );
    assert_eq!(files.generation(), 3);
    let read = files
        .execute(
            &root,
            Request::Read {
                path: "target.txt",
                offset: 0,
                limit: 100,
                reference: None,
            },
        )
        .unwrap();
    assert!(
        matches!(read.result, Ok(Output::Read {bytes,eof:true}) if bytes == b"replaced meanwhile")
    );

    copy_to(&mut v, &mut files, "target.txt");
    key(&mut v, KeyCode::Tab);
    key(&mut v, KeyCode::Return);
    assert!(v.pending());
    v.event(Event::InputReset);
    settle(&mut v, &mut files);
    assert_eq!(files.generation(), 3);

    copy_to(&mut v, &mut files, "target.txt");
    click(&mut v, Focus::DialogConfirm, 0);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.file_message, Some((Some(id), FileMessage::Copied {target,bytes:12,overwritten:true}))
        if Some(*id) == v.change_operation && target.as_str() == "/data/target.txt")
    );
    assert_eq!(files.generation(), 4);
    let read = files
        .execute(
            &root,
            Request::Read {
                path: "target.txt",
                offset: 0,
                limit: 100,
                reference: None,
            },
        )
        .unwrap();
    assert!(matches!(read.result, Ok(Output::Read {bytes,eof:true}) if bytes == b"copy payload"));

    copy_to(&mut v, &mut files, "new.txt");
    assert!(
        matches!(&v.file_message, Some((Some(_), FileMessage::Copied {target,bytes:12,overwritten:false}))
        if target.as_str() == "/data/new.txt")
    );
    assert!(v.dialog.is_none());
    assert_eq!(files.generation(), 5);
}

#[test]
fn rename_dialog_checks_the_original_source_and_refreshes_both_directories() {
    let (mut disk, layout) = with_directories(&["left", "right"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    files
        .execute(
            &Path::root(),
            Request::CreateText {
                path: "left/input.txt",
                text: "payload",
            },
        )
        .unwrap()
        .result
        .unwrap();
    let (mut source, mut destination) = (view(), view());
    for (view, path) in [(&mut source, "/left"), (&mut destination, "/right")] {
        view.execute_pending(&mut files);
        click(view, Focus::FilePath, 0);
        for c in path.chars() {
            view.event(Event::Text(c));
        }
        key(view, KeyCode::Return);
        view.execute_pending(&mut files);
    }
    assert!(source.visible(Focus::RenameEntry));
    assert!(!destination.visible(Focus::RenameEntry));

    let open = |view: &mut View| {
        click(view, Focus::RenameEntry, 0);
        assert_eq!(view.focus, Focus::DialogInput);
        for c in "../right/new name.txt".chars() {
            view.event(Event::Text(c));
        }
    };
    let before = files.operations.iter().count();
    open(&mut source);
    key(&mut source, KeyCode::Escape);
    source.execute_pending(&mut files);
    assert_eq!(files.operations.iter().count(), before);

    open(&mut source);
    files
        .execute(
            &Path::root(),
            Request::CreateText {
                path: "right/peer.txt",
                text: "peer",
            },
        )
        .unwrap()
        .result
        .unwrap();
    source.observe_changes(&files);
    settle(&mut source, &mut files);
    key(&mut source, KeyCode::Return);
    source.execute_pending(&mut files);
    assert!(
        matches!(&source.file_message, Some((Some(_), FileMessage::Failed(shell::Error::Service(error))))
        if error.code == Code::StaleReference && error.source.as_ref().unwrap().as_str() == "/data/left/input.txt")
    );
    assert_eq!(files.generation(), 2);

    open(&mut source);
    click(&mut source, Focus::DialogConfirm, 0);
    source.execute_pending(&mut files);
    settle(&mut source, &mut files);
    destination.observe_changes(&files);
    settle(&mut destination, &mut files);
    let Some((Some(id), FileMessage::Renamed(path))) = &source.file_message else {
        panic!("missing tracked rename")
    };
    assert_eq!(path.as_str(), "/data/right/new name.txt");
    for view in [&source, &destination] {
        assert_eq!(view.change_operation, Some(*id));
        assert_eq!(view.list_generation, 3);
    }
    assert!(source.page.as_ref().unwrap().entries.is_empty());
    assert_eq!(destination.selected_file().unwrap().name, "new name.txt");
    assert_eq!(destination.page.as_ref().unwrap().entries.len(), 2);
}

#[test]
fn file_mutation_dialogs_share_service_and_delete_requires_current_confirmed_reference() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    click(&mut v, Focus::NewDirectory, 0);
    assert_eq!(v.focus, Focus::DialogInput);
    for c in "Folder".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    settle(&mut v, &mut files);
    let Some((Some(creation), FileMessage::Created(path))) = v.file_message.as_ref() else {
        panic!("missing successful directory creation");
    };
    assert_eq!(path.as_str(), "/data/Folder");
    assert_eq!(Some(*creation), v.change_operation);
    assert_eq!(v.selected_entry().unwrap().name, "Folder");

    v.focus = Focus::Input;
    for c in "write accidental.txt x".chars() {
        v.event(Event::Text(c));
    }
    let operations = files.operations.iter().count();
    click(&mut v, Focus::DeleteEntry, 0);
    assert_eq!(v.focus, Focus::DialogCancel);
    assert!(!v.visible(Focus::Input));
    click(&mut v, Focus::Input, 0);
    v.event(Event::Text('x'));
    assert_eq!(v.focus, Focus::DialogCancel);
    key(&mut v, KeyCode::Return);
    assert!(v.dialog.is_none());
    assert!(!v.pending());
    assert_eq!(v.editor.text(), "write accidental.txt x");
    assert_eq!(files.operations.iter().count(), operations);
    assert_eq!(files.generation(), 1);

    click(&mut v, Focus::DeleteEntry, 0);
    key(&mut v, KeyCode::Tab);
    assert_eq!(v.focus, Focus::DialogConfirm);
    key(&mut v, KeyCode::Return);
    assert!(v.pending());
    v.event(Event::InputReset);
    v.execute_pending(&mut files);
    assert!(v.dialog.is_none());
    assert_eq!(v.editor.text(), "write accidental.txt x");
    assert_eq!(files.operations.iter().count(), operations);

    click(&mut v, Focus::DeleteEntry, 0);
    files
        .execute(
            &Path::root(),
            Request::CreateText {
                path: "other.txt",
                text: "keep",
            },
        )
        .unwrap()
        .result
        .unwrap();
    v.observe_changes(&files);
    settle(&mut v, &mut files);
    assert_eq!(v.selected_entry().unwrap().name, "other.txt");
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    assert!(
        matches!(&v.file_message, Some((Some(_), FileMessage::Failed(shell::Error::Service(error))))
        if error.code == Code::StaleReference && error.object.as_ref().unwrap().as_str() == "/data/Folder")
    );
    assert_eq!(files.generation(), 2);

    click(&mut v, Focus::Files, 0);
    assert_eq!(v.selected_entry().unwrap().name, "Folder");
    click(&mut v, Focus::DeleteEntry, 0);
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.file_message, Some((Some(id), FileMessage::Removed(path)))
        if path.as_str() == "/data/Folder" && Some(*id) == v.change_operation)
    );
    let page = v.page.as_ref().unwrap();
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].name, "other.txt");
    assert_eq!(v.editor.text(), "write accidental.txt x");

    click(&mut v, Focus::DeleteEntry, 0);
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.file_message, Some((_, FileMessage::Removed(path)))
        if path.as_str() == "/data/other.txt")
    );
    assert!(v.page.as_ref().unwrap().entries.is_empty());
    assert_eq!(files.generation(), 4);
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
    v.execute_pending(&mut files);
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

    let read = files
        .execute(
            &Path::root(),
            Request::Read {
                path: "diagnostics report.json",
                offset: 0,
                limit: 4096,
                reference: None,
            },
        )
        .unwrap();
    let Ok(Output::Read { bytes, .. }) = read.result else {
        panic!("diagnostic export was not readable");
    };
    assert!(core::str::from_utf8(&bytes).unwrap().contains("diagnostic"));

    click(&mut v, Focus::DiagnosticExport, 0);
    for c in "diagnostics report.json".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    assert!(matches!(
        &v.dialog,
        Some(FileDialog::DiagnosticOverwrite { path }) if path == "/data/diagnostics report.json"
    ));
    let generation = files.generation();
    click(&mut v, Focus::DialogCancel, 0);
    assert!(v.dialog.is_none());
    assert_eq!(files.generation(), generation);

    click(&mut v, Focus::DiagnosticExport, 0);
    for c in "diagnostics report.json".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    assert!(matches!(
        &v.dialog,
        Some(FileDialog::DiagnosticOverwrite { path }) if path == "/data/diagnostics report.json"
    ));
    click(&mut v, Focus::DialogConfirm, 0);
    v.execute_pending(&mut files);
    settle(&mut v, &mut files);
    assert!(v.dialog.is_none());
    assert!(matches!(
        v.results.back().unwrap().reply.result,
        Ok(shell::Output::Overwritten(_))
    ));
}

#[test]
fn deleting_the_displayed_directory_through_an_alias_leaves_parent_navigation_available() {
    let (mut disk, layout) = with_directories(&["Empty"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    click(&mut v, Focus::OpenDirectory, 0);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/Empty");
    command(&mut v, &mut files, "rm EMPTY");
    assert_eq!(
        v.update,
        UpdateState::Refreshing(UpdateReason::CheckPathAlias)
    );
    settle(&mut v, &mut files);
    assert_eq!(v.directory.as_str(), "/data/Empty");
    assert!(matches!(&v.page, Err(shell::Error::Service(error)) if error.code == Code::NotFound));
    assert!(v.change_operation.is_none());
    click(&mut v, Focus::ParentDirectory, 0);
    v.execute_pending(&mut files);
    assert!(v.directory.is_root());
    assert!(v.page.as_ref().unwrap().entries.is_empty());
}

#[test]
fn directory_navigation_is_independent_and_explicit_sync_preserves_draft() {
    let (mut disk, mut layout) = with_directories(&["Drop", "Projects", "Projects/Empty"]);
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    assert!(!v.visible(Focus::ParentDirectory));
    command(&mut v, &mut files, "cd Drop");
    assert_eq!(v.shell.directory().as_str(), "/data/Drop");
    assert!(v.directory.is_root());

    click(&mut v, Focus::Files, 1);
    assert_eq!(v.file_row, 1);
    assert!(!v.pending());
    click(&mut v, Focus::OpenDirectory, 0);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/Projects");
    assert_eq!(v.shell.directory().as_str(), "/data/Drop");
    assert_eq!(v.page.as_ref().unwrap().entries[0].name, "Empty");

    let list = v.list_operation;
    click(&mut v, Focus::FilePath, 0);
    for c in "/missing".chars() {
        v.event(Event::Text(c));
    }
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/Projects");
    assert_eq!(v.list_operation, list);
    assert_eq!(v.page.as_ref().unwrap().entries[0].name, "Empty");
    let Some((
        Some(failed),
        FileMessage::Failed(shell::Error::Service(SystemError {
            code: Code::NotFound,
            ..
        })),
    )) = v.file_message.as_ref()
    else {
        panic!("missing original navigation failure");
    };
    let failed = *failed;
    key(&mut v, KeyCode::Escape);
    click(&mut v, Focus::FileDetails, 0);
    v.execute_pending(&mut files);
    assert!(matches!(&v.details.as_ref().unwrap().result,
        Ok(shell::Output::Explanation { record, .. }) if record.id == failed && record.status == Status::Failed
    ));
    key(&mut v, KeyCode::Return);
    click(&mut v, Focus::Files, 0);
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/Projects/Empty");
    assert!(v.page.as_ref().unwrap().entries.is_empty());

    click(&mut v, Focus::ParentDirectory, 0);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/Projects");
    click(&mut v, Focus::Panels, 0);
    assert!(v.single && v.terminal);
    for c in "pwd".chars() {
        v.event(Event::Text(c));
    }
    click(&mut v, Focus::Panels, 0);
    assert!(v.single && !v.terminal);
    click(&mut v, Focus::OpenTerminal, 0);
    v.execute_pending(&mut files);
    assert!(v.single && v.terminal && v.focus == Focus::Input);
    assert_eq!(v.editor.text(), "pwd");
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    assert!(
        matches!(&v.results.back().unwrap().reply.result, Ok(shell::Output::Directory(path)) if path.as_str() == "/data/Projects")
    );
    assert_eq!(v.directory.as_str(), "/data/Projects");
    assert_eq!(files.generation(), 0);
}

#[test]
fn subdirectory_refresh_uses_current_path_and_checks_case_aliases_without_attribution() {
    let (mut disk, layout) = with_directories(&["Projects"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    click(&mut v, Focus::FilePath, 0);
    for c in "/Projects".chars() {
        v.event(Event::Text(c));
    }
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    assert_eq!(v.directory.as_str(), "/data/Projects");

    command(&mut v, &mut files, "write outside.txt x");
    assert!(!v.pending());
    assert!(v.page.as_ref().unwrap().entries.is_empty());
    command(&mut v, &mut files, "write Projects/inside.txt x");
    let source = v.results.back().unwrap().reply.operation_id;
    settle(&mut v, &mut files);
    assert_eq!(v.change_operation, source);
    assert_eq!(v.page.as_ref().unwrap().entries[0].name, "inside.txt");

    command(&mut v, &mut files, "write PROJECTS/alias.txt x");
    assert_eq!(
        v.update,
        UpdateState::Refreshing(UpdateReason::CheckPathAlias)
    );
    settle(&mut v, &mut files);
    assert!(v.change_operation.is_none());
    assert_eq!(v.page.as_ref().unwrap().entries[1].name, "alias.txt");
    click(&mut v, Focus::Refresh, 0);
    v.execute_pending(&mut files);
    assert_eq!(
        v.page.as_ref().unwrap().directory.as_str(),
        "/data/Projects"
    );
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 2);

    for i in 0..199 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("Projects/page{i:02}.txt"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    click(&mut v, Focus::Refresh, 0);
    v.execute_pending(&mut files);
    assert_eq!(v.page.as_ref().unwrap().entries.len(), PAGE_SIZE);
    click(&mut v, Focus::NextPage, 0);
    v.execute_pending(&mut files);
    let page = v.page.as_ref().unwrap();
    assert_eq!(page.directory.as_str(), "/data/Projects");
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].name, "page198.txt");
}
#[test]
fn real_fat_list_and_graphical_commands_share_operation_and_conflict() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    assert!(v.page.as_ref().unwrap().entries.is_empty());
    command(&mut v, &mut files, "write 'note one.txt' payload");
    let id = v.results.back().unwrap().reply.operation_id.unwrap();
    assert!(matches!(
        v.results.back().unwrap().reply.result,
        Ok(shell::Output::Created(_))
    ));
    // 写入与重新查询分轮执行；T11 无需手动刷新便显示服务返回的新项。
    assert!(v.page.as_ref().unwrap().entries.is_empty());
    settle(&mut v, &mut files);
    assert_eq!(v.page.as_ref().unwrap().entries[0].name, "note one.txt");
    v.activate(Focus::Details);
    v.execute_pending(&mut files);
    let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result else {
        panic!()
    };
    assert_eq!((record.id, record.status), (id, Status::Succeeded));
    assert!(record.partial_effect.persistence_confirmed);
    command(&mut v, &mut files, "write 'note one.txt' different");
    assert!(matches!(
        &v.results.back().unwrap().reply.result,
        Err(shell::Error::Service(SystemError {
            code: Code::AlreadyExists,
            ..
        }))
    ));
    command(&mut v, &mut files, "cat 'note one.txt'");
    assert!(
        matches!(&v.results.back().unwrap().reply.result,Ok(shell::Output::Bytes {bytes,..}) if bytes==b"payload")
    );
    let count = files.operations.iter().count();
    command(&mut v, &mut files, "write missing");
    assert!(v.results.back().unwrap().reply.operation_id.is_none());
    assert_eq!(files.operations.iter().count(), count);
}
#[test]
fn pages_remain_accessible_and_stale_cursor_is_visible() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    for i in 0..201 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("f{i:02}"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    let mut v = view();
    v.execute_pending(&mut files);
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 200);
    for _ in 0..201 {
        v.activate(Focus::FilesDown);
    }
    assert_eq!(v.file_row, 199);
    assert!(v.file_scroll > 0);
    v.activate(Focus::NextPage);
    v.execute_pending(&mut files);
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 1);
    assert_eq!(v.selected_entry().unwrap().name, "f200");
    assert!(v.page.as_ref().unwrap().next.is_none());
    v.activate(Focus::Refresh);
    v.execute_pending(&mut files);
    let old = v.page.as_ref().unwrap().next.clone().unwrap();
    command(&mut v, &mut files, "write new x");
    settle(&mut v, &mut files);
    assert!(
        v.page
            .as_ref()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.name == "new")
    );
    // 自动查找使用新游标；原服务的旧游标拒绝契约仍保留，不修改代次冒充有效。
    assert!(matches!(
        files
            .execute(
                &Path::root(),
                Request::List {
                    path: "/data",
                    cursor: Some(&old)
                }
            )
            .unwrap()
            .result,
        Err(SystemError {
            code: Code::StaleReference,
            ..
        })
    ));
    v.activate(Focus::Refresh);
    v.execute_pending(&mut files);
    assert!(v.page.is_ok());
}

#[test]
fn file_preview_uses_the_selected_utf8_reference_and_preserves_terminal_draft() {
    let (mut disk, layout) = formatted();
    let mut long = vec![b'\n'; 65_525];
    long.extend_from_slice(b"last-line!\nmore");
    seed_files(
        &mut disk,
        &layout,
        &[
            ("萝卜.txt", b"first file"),
            ("山河.txt", "第二个\r\nline".as_bytes()),
            ("binary.txt", b"\0payload"),
            ("long.txt", &long),
        ],
    );
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    v.event(Event::Text('x'));
    click(&mut v, Focus::Files, 1);
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    let reply = v.details.as_ref().unwrap();
    assert!(matches!(&reply.result,
        Ok(shell::Output::Preview(preview)) if preview.text() == Some("第二个\r\nline")
    ));
    let record = files.operations.iter().last().unwrap();
    assert_eq!(Some(record.id), reply.operation_id);
    assert_eq!(record.target.as_ref().unwrap().as_str(), "/data/山河.txt");
    let display = v.detail_text();
    assert!(display.missing_glyphs);
    assert!(display.lines.iter().any(|s| s == "/data/??.txt"));
    assert!(display.lines.iter().any(|s| s == "line"));
    key(&mut v, KeyCode::Escape);
    assert!(v.details.is_none());
    assert_eq!(v.focus, Focus::Files);
    assert_eq!(v.editor.text(), "x");
    assert_eq!(v.file_row, 1);
    assert_eq!(files.generation(), 0);

    click(&mut v, Focus::Files, 2);
    click(&mut v, Focus::PreviewFile, 0);
    v.execute_pending(&mut files);
    assert!(v.detail_text().lines.join("\n").contains("binary data"));
    key(&mut v, KeyCode::Escape);

    click(&mut v, Focus::Files, 3);
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    assert!(v.detail_text().lines.join("\n").contains("first 64 KiB"));
    key(&mut v, KeyCode::End);
    let end = v.detail_text();
    assert!(v.detail_scroll > 65_000);
    assert!(end.lines.iter().any(|line| line == "last-line!"));
    assert!(end.lines.len() <= Layout::new(&v).detail_rows());
    key(&mut v, KeyCode::Home);
    assert_eq!(v.detail_scroll, 0);
    key(&mut v, KeyCode::Escape);

    click(&mut v, Focus::Files, 0);
    click(&mut v, Focus::PreviewFile, 0);
    files
        .execute(
            &Path::root(),
            Request::Rename {
                source: "萝卜.txt",
                destination: "moved.txt",
                reference: None,
            },
        )
        .unwrap()
        .result
        .unwrap();
    v.execute_pending(&mut files);
    assert!(matches!(
        v.details.as_ref().unwrap().result,
        Err(shell::Error::Service(SystemError {
            code: Code::StaleReference,
            ..
        }))
    ));
}
#[test]
fn input_reset_cancels_pending_command_and_clicks_require_matching_release() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    for c in "write accidental x".chars() {
        v.event(Event::Text(c));
    }
    key(&mut v, KeyCode::Return);
    v.event(Event::InputReset);
    v.execute_pending(&mut files);
    assert!(v.results.is_empty());
    assert!(v.editor.text().is_empty());
    assert!(!v.pending());
    assert_eq!(v.modifiers, Modifiers::default());
    let r = Layout::new(&v)
        .controls
        .iter()
        .find(|(f, _)| *f == Focus::Refresh)
        .unwrap()
        .1;
    v.pointer = r.top_left;
    v.event(Event::PointerButton { down: true });
    v.pointer = Point::new(0, 0);
    v.event(Event::PointerButton { down: false });
    assert!(!v.pending());
    v.pointer = r.top_left;
    v.event(Event::PointerButton { down: true });
    v.event(Event::PointerButton { down: false });
    assert!(v.pending());
}
#[test]
fn rendering_handles_minimum_single_panels_and_long_original_bytes() {
    for (w, h) in [(320, 240), (800, 600), (1024, 768)] {
        let mut v = View::new(Geometry::new(w, h).unwrap());
        let mut pixels = vec![0; v.geometry.pixels()];
        v.render(&mut Surface::new(v.geometry, &mut pixels).unwrap());
        v.details = Some(shell::Reply {
            command_id: 1,
            operation_id: None,
            result: Ok(shell::Output::Bytes {
                bytes: vec![0xff; 4096],
                eof: false,
                offset: 0,
            }),
        });
        v.render(&mut Surface::new(v.geometry, &mut pixels).unwrap());
        assert!(!v.dirty());
        for _ in 0..FOCUS.len() * 2 {
            key(&mut v, KeyCode::Tab);
            assert!(v.visible(v.focus));
        }
    }
    let mut t = Text::new(10);
    let _ = write!(t, "萝卜\n{}", "x".repeat(100_000));
    assert!(t.missing_glyphs && t.truncated);
    assert_eq!(t.lines[0], "??");
    assert!(t.lines.len() <= text::ROWS);
    let bytes: Vec<u8> = vec![0, 0xff, 0xe4, 0xb8, 0xad];
    let mut v = view();
    v.results.push_back(CommandResult {
        line: String::from("cat raw"),
        reply: shell::Reply {
            command_id: 1,
            operation_id: None,
            result: Ok(shell::Output::Bytes {
                bytes: bytes.clone(),
                eof: true,
                offset: 0,
            }),
        },
    });
    assert!(v.output_text().lines.join("\n").contains("00 ff e4 b8 ad"));
    assert!(matches!(&v.results[0].reply.result,Ok(shell::Output::Bytes{bytes:b,..})if *b==bytes));
}

#[test]
fn readonly_and_failed_write_remain_failed_in_details_and_later_queries() {
    let (mut disk, mut layout) = formatted();
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    command(&mut v, &mut files, "write denied x");
    assert!(matches!(
        &v.results.back().unwrap().reply.result,
        Err(shell::Error::Service(SystemError {
            code: Code::ReadOnly,
            ..
        }))
    ));
    v.activate(Focus::Details);
    v.execute_pending(&mut files);
    let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result else {
        panic!()
    };
    assert_eq!(record.status, Status::Failed);
    command(&mut v, &mut files, "ls");
    assert!(v.results.back().unwrap().reply.result.is_ok());
    // 在新服务直接提交写入；注入仍由既有 FAT 适配器消费，UI 不伪造失败。
    let (mut disk, layout) = formatted();
    let mut backend = FatBackend::new(&mut disk, layout);
    backend.inject(Stage::FileSync);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let mut v = view();
    v.pending = None;
    command(&mut v, &mut files, "write partial payload");
    let id = v.results.back().unwrap().reply.operation_id.unwrap();
    v.activate(Focus::Details);
    v.execute_pending(&mut files);
    let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result else {
        panic!()
    };
    assert_eq!(record.id, id);
    assert_eq!(record.status, Status::Failed);
    assert!(!record.partial_effect.persistence_confirmed);
    assert!(record.partial_effect.may_have_changed);
    v.details = None;
    v.activate(Focus::Refresh);
    v.execute_pending(&mut files);
    assert!(matches!(
        v.page,
        Err(shell::Error::Service(SystemError {
            code: Code::Offline,
            ..
        }))
    ));
}

#[test]
fn overflow_is_not_submitted_and_output_history_is_bounded() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    for c in "write shortened "
        .chars()
        .chain(core::iter::repeat_n('x', 4096))
    {
        v.event(Event::Text(c));
    }
    let count = files.operations.iter().count();
    key(&mut v, KeyCode::Return);
    v.execute_pending(&mut files);
    assert_eq!(files.operations.iter().count(), count);
    assert!(v.results.is_empty());
    for _ in 0..20 {
        command(&mut v, &mut files, "help");
    }
    assert_eq!((v.results.len(), v.evicted), (16, 4));
    assert!(v.results.iter().map(results::result_bytes).sum::<usize>() <= RESULT_BYTES);
    let before = v.selected;
    v.activate(Focus::PreviousResult);
    assert_eq!(v.selected, before - 1);
}

#[test]
fn automatic_refresh_locates_new_file_across_pages_without_rewriting_history_or_draft() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    for i in 0..201 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("p{i:03}.txt"),
                    text: "seed",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    let mut v = view();
    v.execute_pending(&mut files);
    command(&mut v, &mut files, "ls");
    let mut snapshot = String::new();
    shell::render::reply(&mut snapshot, &v.results[0].reply).unwrap();
    command(&mut v, &mut files, "write newest.txt payload");
    let id = v.results.back().unwrap().reply.operation_id.unwrap();
    assert!(matches!(v.update,UpdateState::Refreshing(UpdateReason::Operation(op))if op==id));
    v.event(Event::Text('h'));
    assert_eq!(v.editor.text(), "h");
    let mut pages = 0;
    while v.pending() {
        v.execute_pending(&mut files);
        pages += 1;
        assert!(pages <= 2);
    }
    assert_eq!(pages, 2);
    assert_eq!(
        v.page.as_ref().unwrap().entries[v.file_row].name,
        "newest.txt"
    );
    assert_eq!(v.change_operation, Some(id));
    assert_eq!(v.editor.text(), "h");
    let mut after = String::new();
    shell::render::reply(&mut after, &v.results[0].reply).unwrap();
    assert_eq!(snapshot, after);
    v.activate(Focus::FileDetails);
    v.execute_pending(&mut files);
    let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result else {
        panic!()
    };
    assert_eq!(record.id, id);
    assert_eq!(record.status, Status::Succeeded);
}

#[test]
fn unrelated_directory_change_and_pure_rejections_do_not_reload_root() {
    use crate::storage::{
        Partition,
        stream::{State, Stream},
    };
    let (mut disk, layout) = formatted();
    {
        let state = State::default();
        let mut stream = Stream::new(Partition::open(&mut disk, &layout).unwrap(), &state);
        let fs = fatfs::FileSystem::new(&mut stream, fatfs::FsOptions::new()).unwrap();
        fs.root_dir().create_dir("folder").unwrap();
        fs.unmount().unwrap();
    }
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    let initial = v.list_operation;
    files
        .execute(
            &Path::root(),
            Request::CreateText {
                path: "folder/inside.txt",
                text: "nested",
            },
        )
        .unwrap()
        .result
        .unwrap();
    assert!(v.observe_changes(&files));
    assert!(!v.pending());
    assert_eq!(v.list_operation, initial);
    command(&mut v, &mut files, "write folder/inside.txt again");
    assert!(!v.pending());
    assert_eq!(v.list_operation, initial);
    assert!(matches!(
        &v.results.back().unwrap().reply.result,
        Err(shell::Error::Service(SystemError {
            code: Code::AlreadyExists,
            ..
        }))
    ));
    command(&mut v, &mut files, "write missing");
    assert!(!v.pending());
    assert_eq!(v.list_operation, initial);
}

#[test]
fn event_gap_is_visible_and_consumed_event_eviction_is_not_a_gap() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    for i in 0..40 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("lost{i:02}"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    v.observe_changes(&files);
    assert_eq!(
        v.update,
        UpdateState::Refreshing(UpdateReason::MissedEvents)
    );
    files
        .execute(
            &Path::root(),
            Request::CreateText {
                path: "arrived-before-requery",
                text: "x",
            },
        )
        .unwrap()
        .result
        .unwrap();
    v.observe_changes(&files);
    settle(&mut v, &mut files);
    assert_eq!(v.update, UpdateState::Refreshed(UpdateReason::MissedEvents));
    assert!(v.change_operation.is_none());
    assert_eq!(v.list_generation, 41);
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 41);
    for i in 0..40 {
        let r = files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("seen{i:02}"),
                    text: "x",
                },
            )
            .unwrap();
        r.result.unwrap();
        v.observe_changes(&files);
        settle(&mut v, &mut files);
        assert_eq!(
            v.update,
            UpdateState::Refreshed(UpdateReason::Operation(r.operation_id))
        );
    }
    assert!(files.changes.evicted > 0);
}

#[test]
fn partial_write_triggers_failed_refresh_and_details_keep_original_write() {
    let (mut disk, layout) = formatted();
    let mut backend = FatBackend::new(&mut disk, layout);
    backend.inject(Stage::FileSync);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    command(&mut v, &mut files, "write failed.txt payload");
    let id = v.results.back().unwrap().reply.operation_id.unwrap();
    settle(&mut v, &mut files);
    assert_eq!(v.update, UpdateState::Failed(UpdateReason::Operation(id)));
    assert!(matches!(
        &v.page,
        Err(shell::Error::Service(SystemError {
            code: Code::Offline,
            ..
        }))
    ));
    let result = v.output_text().lines.join("\n");
    for line in [
        "FAILED Io at FileSync",
        "Bytes accepted: 7",
        "Target state: unknown",
        "Persistence: unknown",
    ] {
        assert!(result.contains(line), "{result}");
    }
    v.activate(Focus::Files);
    v.execute_pending(&mut files);
    let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result else {
        panic!()
    };
    assert_eq!(
        (record.id, record.status, record.stage),
        (id, Status::Failed, Stage::FileSync)
    );
    assert!(!record.partial_effect.persistence_confirmed);
    assert_eq!(record.last_completed, Some(Stage::Write));
    let details = v.detail_text().lines.join("\n");
    assert!(
        details.contains("Target state: unknown") && details.contains("Persistence: unknown"),
        "{details}"
    );
    assert!(matches!(
        &v.results.back().unwrap().reply.result,
        Err(shell::Error::Service(SystemError {
            stage: Stage::FileSync,
            ..
        }))
    ));
}

#[test]
fn queued_copy_keeps_last_directory_snapshot_and_returns_to_its_workbench_command() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("source.bin", &[0x42; 8193])]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    files.enable_cooperative_copy();
    let mut v = view();
    v.execute_pending(&mut files);
    let old_list = v.list_operation;
    command(&mut v, &mut files, "cp source.bin new.bin");
    let id = files.active_copy().unwrap().id;
    assert!(v.results.is_empty());
    let completed = files
        .run_queued_copy(|files, progress| {
            if progress.written_bytes == 4096 {
                v.activate(Focus::Refresh);
                v.execute_pending(files);
                assert_eq!(v.list_operation, old_list);
                assert_eq!(v.page.as_ref().unwrap().entries.len(), 1);
                command(&mut v, files, "system");
                assert!(matches!(
                    v.results.back().unwrap().reply.result,
                    Ok(shell::Output::Table(_))
                ));
            }
        })
        .unwrap();
    v.complete_copy(completed, |reply| {
        assert_eq!(reply.operation_id, Some(id));
        assert_eq!(reply.command_id, 1);
        assert!(matches!(
            reply.result,
            Ok(shell::Output::Copied { bytes: 8193, .. })
        ));
    });
    v.observe_changes(&files);
    settle(&mut v, &mut files);
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 2);
    assert_eq!(v.results.back().unwrap().line, "cp source.bin new.bin");
    assert_eq!(
        v.update,
        UpdateState::Refreshed(UpdateReason::Operation(id))
    );
}

#[test]
fn continuous_changes_stop_refresh_and_explicit_reload_recovers() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    for i in 0..6 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("burst{i}"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
        v.observe_changes(&files);
    }
    assert_eq!(v.update, UpdateState::Unstable);
    assert!(!v.pending());
    v.activate(Focus::Refresh);
    v.execute_pending(&mut files);
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 6);
    assert_eq!(v.update, UpdateState::Idle);
    command(&mut v, &mut files, "write after.txt yes");
    settle(&mut v, &mut files);
    assert_eq!(
        v.page.as_ref().unwrap().entries[v.file_row].name,
        "after.txt"
    );
}

#[test]
fn new_service_reloads_list_but_old_results_do_not_alias_new_records() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    command(&mut v, &mut files, "write previous.txt old");
    settle(&mut v, &mut files);
    let old = v.results.back().unwrap().reply.operation_id;
    let (mut disk2, layout2) = formatted();
    let mut next = FileService::new(FatBackend::new(&mut disk2, layout2), BootId([2; 16])).unwrap();
    v.observe_changes(&next);
    settle(&mut v, &mut next);
    assert_eq!(v.update, UpdateState::Refreshed(UpdateReason::NewService));
    assert!(v.page.as_ref().unwrap().entries.is_empty());
    assert_eq!(v.results.back().unwrap().reply.operation_id, old);
    v.activate(Focus::Details);
    v.execute_pending(&mut next);
    assert!(matches!(
        v.details.as_ref().unwrap().result,
        Err(shell::Error::ForeignBoot)
    ));
}

#[test]
fn failed_list_keeps_original_io_cause_instead_of_replacing_it_with_offline() {
    struct FailSecondList<B: Backend> {
        inner: B,
        lists: usize,
    }
    impl<B: Backend> Backend for FailSecondList<B> {
        fn volume(&self) -> Result<VolumeInfo, crate::storage::gpt::Error> {
            self.inner.volume()
        }
        fn run(
            &mut self,
            path: &Path,
            request: BackendRequest<'_>,
            progress: &mut Progress,
        ) -> Result<Data, Cause> {
            if matches!(request, BackendRequest::List { .. }) {
                self.lists += 1;
                if self.lists == 2 {
                    progress.enter(Stage::List, Status::Running);
                    return Err(Cause::Contract(Code::Io));
                }
            }
            self.inner.run(path, request, progress)
        }
    }
    let (mut disk, layout) = formatted();
    let backend = FailSecondList {
        inner: FatBackend::new(&mut disk, layout),
        lists: 0,
    };
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let mut v = view();
    v.execute_pending(&mut files);
    command(&mut v, &mut files, "write created.txt payload");
    settle(&mut v, &mut files);
    assert!(matches!(
        &v.page,
        Err(shell::Error::Service(SystemError {
            code: Code::Io,
            stage: Stage::List,
            ..
        }))
    ));
    assert_eq!(v.volume.unwrap().mount_state, MountState::Offline);
    let query = v.list_operation;
    for _ in 0..5 {
        v.observe_changes(&files);
        v.execute_pending(&mut files);
    }
    assert!(!v.pending());
    assert_eq!(v.list_operation, query);
    assert!(matches!(
        &v.page,
        Err(shell::Error::Service(SystemError {
            code: Code::Io,
            stage: Stage::List,
            ..
        }))
    ));
    let id = query.unwrap();
    let volume = files.volume().unwrap();
    command(
        &mut v,
        &mut files,
        &format!("inspect volume {:032x}", u128::from_be_bytes(volume.id.0)),
    );
    let reply = &v.results.back().unwrap().reply;
    assert!(reply.operation_id.is_none());
    let Ok(shell::Output::Table(table)) = &reply.result else {
        panic!("offline volume status")
    };
    let row = table.rows().next().unwrap();
    assert_eq!(row[5], shell::query::Value::Text("offline".into()));
    assert_eq!(row[6], shell::query::Value::Text(format!("{id}").into()));
    v.activate(Focus::Details);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.details.as_ref().unwrap().result, Ok(shell::Output::Explanation { record, .. })
        if record.id == id && record.error.as_ref().is_some_and(|error| error.code == Code::Io && error.stage == Stage::List))
    );
    assert_eq!(files.volume_failure(), Some(id));
}
