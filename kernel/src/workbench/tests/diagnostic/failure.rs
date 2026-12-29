//! 通过文件面板和终端的真实控件核对失败身份、可见内容和恢复。
use super::*;
use crate::input_view::style;
use embedded_graphics::{
    mono_font::{
        MonoTextStyle,
        ascii::{FONT_6X10, FONT_10X20},
    },
    pixelcolor::Rgb888,
    prelude::Drawable,
    text::{Baseline, Text as Label},
};

// 只比较一行的前景像素。预期文本直接来自验收字段，不从屏幕反推。
fn assert_label(v: &mut View, origin: Point, value: &str, color: Rgb888) {
    let g = v.geometry();
    let mut actual = vec![0; g.pixels()];
    v.render(&mut Surface::new(g, &mut actual).unwrap());
    let mut expected = vec![0; g.pixels()];
    let font = if g.width() == 320 {
        &FONT_6X10
    } else {
        &FONT_10X20
    };
    Label::with_baseline(
        value,
        origin,
        MonoTextStyle::new(font, color),
        Baseline::Top,
    )
    .draw(&mut Surface::new(g, &mut expected).unwrap())
    .unwrap();
    let x = origin.x as usize;
    let y = origin.y as usize;
    let len = value.len() * font.character_size.width as usize;
    assert!(x + len <= g.width() as usize);
    let ink = *expected.iter().find(|&&px| px != 0).unwrap();
    for py in y..y + font.character_size.height as usize {
        let start = py * g.width() as usize + x;
        assert!(
            (start..start + len).all(|i| (actual[i] == ink) == (expected[i] == ink)),
            "missing or obscured label {value} at {origin:?}"
        );
    }
}

fn files_view(width: u64, height: u64, files: &mut FileService<impl Backend>) -> View {
    let mut v = View::new(Geometry::new(width, height).unwrap());
    settle(&mut v, files);
    if v.single {
        click(&mut v, Focus::Panels, 0);
    }
    assert!(Layout::new(&v).files.is_some());
    v
}

fn export(v: &mut View, files: &mut FileService<impl Backend>, target: &str) -> OperationId {
    click(v, Focus::DiagnosticExport, 0);
    for ch in target.chars() {
        v.event(Event::Text(ch));
    }
    key(v, KeyCode::Return);
    assert!(v.pending());
    settle(v, files);
    assert!(v.dialog.is_none());
    v.results.back().unwrap().reply.operation_id.unwrap()
}

fn open_failure(v: &mut View, files: &mut FileService<impl Backend>, id: OperationId) {
    let before = files.next_operation_id();
    let error = files.operation(id).unwrap().error.as_ref().unwrap();
    let status = Layout::new(v)
        .controls
        .into_iter()
        .find(|(f, _)| *f == Focus::FileDetails)
        .unwrap()
        .1;
    assert_label(
        v,
        status.top_left,
        &format!("{:?} ({:?})  Details", error.code, error.stage),
        style::ERROR,
    );
    click(v, Focus::FileDetails, 0);
    settle(v, files);
    assert_eq!(v.focus, Focus::CloseDetails);
    let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result else {
        panic!("file pane should explain the failed operation");
    };
    assert_eq!(record.id, id);
    assert_eq!(record.status, Status::Failed);
    assert_eq!(record, files.operation(id).unwrap());
    assert_eq!(files.next_operation_id(), before);
}

#[test]
fn file_sync_failure_can_be_read_page_by_page_and_queried_after_close() {
    for (width, height) in [(320, 240), (1024, 768)] {
        let (mut disk, layout) = formatted();
        let mut backend = FatBackend::new(&mut disk, layout);
        backend.inject(Stage::FileSync);
        let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
        let mut v = files_view(width, height, &mut files);
        let id = export(&mut v, &mut files, "fail.json");
        assert_eq!(v.update, UpdateState::Failed(UpdateReason::Operation(id)));
        let record = files.operation(id).unwrap().clone();
        let effect = record.partial_effect;
        assert_eq!(record.last_completed, Some(Stage::Write));
        assert_eq!(record.stage, Stage::FileSync);
        assert!(effect.created && effect.may_have_changed && effect.written_bytes > 0);
        assert_eq!(effect.target_state, Some(TargetState::Unknown));
        assert!(!effect.persistence_confirmed);
        open_failure(&mut v, &mut files, id);
        // 详情展开后旧状态栏的位置落在正文上。移走指针，独立核对未遮挡的字形。
        v.event(Event::PointerMove {
            dx: -v.pointer.x as i16,
            dy: -v.pointer.y as i16,
        });
        let total = v.detail_text().lines.len();
        let layout = Layout::new(&v);
        let rows = layout.detail_rows();
        let body = layout.detail.unwrap().top_left + Point::new(8, layout.row as i32 + 8);
        let mut read = Vec::new();
        let mut pages = 0;
        for _ in 0..total {
            let top = v.detail_scroll;
            assert!(
                top <= read.len(),
                "skipped rows at {width}: {} -> {top}",
                read.len()
            );
            let text = v.detail_text();
            pages += 1;
            for (i, line) in text
                .lines
                .into_iter()
                .enumerate()
                .take(top + rows)
                .skip(read.len())
            {
                if line.starts_with("Target: ")
                    || line.starts_with("Bytes accepted: ")
                    || line.starts_with("Persistence: ")
                    || line.starts_with("Last completed: ")
                {
                    assert_label(
                        &mut v,
                        body + Point::new(0, ((i - top) as u32 * layout.row) as i32),
                        &line,
                        style::TEXT,
                    );
                }
                read.push(line);
            }
            if read.len() == total {
                break;
            }
            click(&mut v, Focus::DetailsDown, 0);
            assert!(v.detail_scroll > top);
        }
        assert_eq!(read.len(), total);
        for _ in 1..pages {
            let top = v.detail_scroll;
            click(&mut v, Focus::DetailsUp, 0);
            assert!(v.detail_scroll < top && top - v.detail_scroll <= rows);
        }
        assert_eq!(v.detail_scroll, 0);
        for field in [
            format!("Operation {id}"),
            String::from("Failed at FileSync"),
            String::from("Last completed: Write"),
            String::from("Target: /data/fail.json"),
            format!("Bytes accepted: {}", effect.written_bytes),
            String::from("Persistence: unknown"),
            String::from("Target state: unknown"),
        ] {
            assert!(read.contains(&field), "missing {field}: {read:?}");
        }
        click(&mut v, Focus::CloseDetails, 0);
        assert!(v.details.is_none());
        if v.single {
            click(&mut v, Focus::Panels, 0);
        }
        let before = files.next_operation_id();
        command(&mut v, &mut files, &format!("explain {id}"));
        let Ok(shell::Output::Explanation {
            record: original, ..
        }) = &v.results.back().unwrap().reply.result
        else {
            panic!("lost original failure after closing details");
        };
        assert_eq!(original, &record);
        assert_eq!(files.next_operation_id(), before);
        assert_eq!(v.results[0].reply.operation_id, Some(id));
    }
}

#[test]
fn read_only_rejection_opens_the_attempt_not_the_directory_listing() {
    let (mut disk, mut layout) = formatted();
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = files_view(320, 240, &mut files);
    let id = export(&mut v, &mut files, "readonly.json");
    assert_ne!(Some(id), v.list_operation);
    open_failure(&mut v, &mut files, id);
    assert!(
        v.detail_text()
            .lines
            .iter()
            .any(|line| line == "Error: ReadOnly")
    );
}

#[test]
fn offline_rejection_does_not_reopen_the_previous_partial_write() {
    let (mut disk, layout) = formatted();
    let mut backend = FatBackend::new(&mut disk, layout);
    backend.inject(Stage::FileSync);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let mut v = files_view(320, 240, &mut files);
    let first = export(&mut v, &mut files, "first.json");
    let second = export(&mut v, &mut files, "second.json");
    assert_ne!(first, second);
    open_failure(&mut v, &mut files, second);
    let lines = v.detail_text().lines;
    assert!(lines.iter().any(|s| s == "Target: /data/second.json"));
    assert!(lines.iter().any(|s| s == "Error: Offline"));
    assert_eq!(v.results[0].reply.operation_id, Some(first));
}

#[test]
fn evicted_failure_is_not_replaced_by_another_operation() {
    let (mut disk, mut layout) = formatted();
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = files_view(320, 240, &mut files);
    let id = export(&mut v, &mut files, "readonly.json");
    for _ in 0..256 {
        files
            .execute(
                &Path::root(),
                Request::List {
                    path: "/data",
                    cursor: None,
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    let next = files.next_operation_id();
    let evicted = files.operations.evicted;
    assert!(evicted > 0);
    assert_eq!(v.file_detail_operation(), Some(id));
    click(&mut v, Focus::FileDetails, 0);
    settle(&mut v, &mut files);
    assert_eq!(
        v.details.as_ref().unwrap().result.as_ref().err(),
        Some(&shell::Error::OperationEvicted { evicted })
    );
    assert!(
        v.detail_text()
            .lines
            .join("")
            .contains("Operation record evicted.")
    );
    key(&mut v, KeyCode::Escape);
    assert!(v.details.is_none());
    assert_eq!(v.focus, Focus::Files);
    assert_eq!(v.results[0].reply.operation_id, Some(id));
    assert_eq!(files.next_operation_id(), next);
}

#[test]
fn only_terminal_can_focus_a_report_and_foreign_focus_does_not_write() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut v = files_view(1024, 768, &mut files);
    let original = export(&mut v, &mut files, "plain.json");
    let next = files.next_operation_id().unwrap();
    let foreign = OperationId {
        boot: BootId([2; 16]),
        ..original
    };
    command(
        &mut v,
        &mut files,
        &format!("diagnose export foreign.json {foreign}"),
    );
    let rejected = &v.results.back().unwrap().reply;
    assert_eq!(
        rejected.result.as_ref().err(),
        Some(&shell::Error::ForeignBoot)
    );
    assert!(rejected.operation_id.is_none() && v.dialog.is_none());
    assert_eq!(v.file_detail_operation(), Some(original));
    assert_eq!(files.next_operation_id(), Ok(next));
    command(
        &mut v,
        &mut files,
        &format!(r#"diagnose export "diagnostics report.json" {original}"#),
    );
    settle(&mut v, &mut files);
    assert_eq!(v.results.back().unwrap().reply.operation_id, Some(next));
    let report = read_report(&mut files);
    assert!(report.contains(&format!(r#""focus_operation_id":"{original}""#)));
    assert!(report.contains(&format!(r#""export_operation_id":"{next}""#)));
}

#[test]
fn missing_volume_keeps_startup_details_separate_from_export_rejection() {
    use crate::storage::gpt;
    let (mut disk, _) = formatted();
    let error = gpt::Error::Invalid {
        primary: gpt::Issue::HeaderCrc,
        backup: gpt::Issue::HeaderCrc,
    };
    let mut files =
        FileService::new(FatBackend::from_gpt(&mut disk, Err(error)), BootId([1; 16])).unwrap();
    let mut v = files_view(1024, 768, &mut files);
    let startup = files.volume_failure().unwrap();
    let rejected = export(&mut v, &mut files, "offline.json");
    assert_ne!(startup, rejected);
    assert_eq!(v.file_detail_operation(), Some(startup));
    let status = Layout::new(&v)
        .controls
        .into_iter()
        .find(|(f, _)| *f == Focus::FileDetails)
        .unwrap()
        .1;
    assert_label(
        &mut v,
        status.top_left,
        "Offline. Startup details",
        style::ERROR,
    );
    for (focus, id, stage) in [
        (Focus::FileDetails, startup, Stage::Mount),
        (Focus::Details, rejected, Stage::Validate),
    ] {
        click(&mut v, focus, 0);
        settle(&mut v, &mut files);
        let Ok(shell::Output::Explanation { record, .. }) = &v.details.as_ref().unwrap().result
        else {
            panic!("missing explanation");
        };
        assert_eq!((record.id, record.stage), (id, stage));
        click(&mut v, Focus::CloseDetails, 0);
    }
}
