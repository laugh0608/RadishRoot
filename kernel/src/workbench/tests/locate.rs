//! 从图形输入进入真实 FAT 服务。文件夹具和期望顺序独立给出。
use super::*;
use crate::workbench::locate::Feedback;

fn locate<B: Backend>(v: &mut View, files: &mut FileService<B>) {
    click(v, Focus::Locate, 0);
    settle(v, files);
}

#[test]
fn wrapped_rows_and_keyboard_select_the_original_record_on_a_readonly_page() {
    let (mut disk, mut layout) = with_directories(&["Work", "Other"]);
    let long = "Work/long file name with a suffix.txt";
    seed_files(
        &mut disk,
        &layout,
        &[
            (long, b"long"),
            ("Work/山.txt", b"mountain"),
            ("Work/河.txt", b"river"),
            ("Other/河.txt", b"other"),
        ],
    );
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([7; 16])).unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    click(&mut v, Focus::OpenDirectory, 0);
    settle(&mut v, &mut files);
    command(&mut v, &mut files, "cd /data/Other");
    command(&mut v, &mut files, "ls /data/Work");
    let source = v.results.back().unwrap().reply.operation_id;
    for c in "pd".chars() {
        v.event(Event::Text(c));
    }
    key(&mut v, KeyCode::ArrowLeft);
    let l = Layout::new(&v);
    let output = v.output_text();
    let header = output
        .lines
        .iter()
        .position(|s| s.starts_with("Name"))
        .unwrap();
    let at = |row: usize| l.output.top_left + Point::new(2, (row as u32 * l.row + 2) as i32);
    assert_eq!(l.output_record_at(&v, at(header)), None);
    assert_eq!(l.output_record_at(&v, at(header + 2)), Some(0));
    v.pointer = at(header + 2);
    v.event(Event::PointerButton { down: true });
    v.event(Event::PointerButton { down: false });
    assert_eq!(v.focus, Focus::Record);
    assert!(!v.pending());
    key(&mut v, KeyCode::ArrowDown);
    key(&mut v, KeyCode::ArrowDown);
    assert_eq!(v.locate_target().unwrap().name, "河.txt");
    key(&mut v, KeyCode::Tab);
    assert_eq!(v.focus, Focus::Locate);
    key(&mut v, KeyCode::Return);
    settle(&mut v, &mut files);
    assert_eq!(
        v.selected_entry().unwrap().reference.path.as_str(),
        "/data/Work/河.txt"
    );
    assert_eq!((v.file_row, v.focus), (2, Focus::Files));
    assert_eq!(v.shell.directory().as_str(), "/data/Other");
    assert_eq!((v.editor.text(), v.editor.cursor()), ("pd", 1));
    assert_eq!(v.file_detail_operation(), source);
    assert_ne!(v.list_operation, source);
    key(&mut v, KeyCode::Return);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.details.as_ref().unwrap().result, Ok(shell::Output::Preview(p)) if p.bytes() == b"river")
    );
    click(&mut v, Focus::CloseDetails, 0);
    key(&mut v, KeyCode::ArrowUp);
    assert_ne!(v.file_detail_operation(), source);
    assert_eq!(files.generation(), 0);
}

fn many_files() -> (services::tests::Disk, crate::storage::gpt::Layout) {
    let (mut disk, layout) = with_directories(&["many"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([8; 16])).unwrap();
    for i in 0..201 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("many/p{i:03}.txt"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    (disk, layout)
}

#[test]
fn locating_item_201_commits_only_the_matching_page_and_keeps_terminal_cursor() {
    let (mut disk, layout) = many_files();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([3; 16])).unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    click(&mut v, Focus::Panels, 0);
    command(&mut v, &mut files, "ls many");
    command(&mut v, &mut files, "ls --next");
    let source = v.results.back().unwrap().reply.operation_id;
    command(&mut v, &mut files, "ls many");
    click(&mut v, Focus::PreviousResult, 0);
    click(&mut v, Focus::Locate, 0);
    let old_page = v.list_operation;
    v.execute_pending(&mut files);
    assert!(v.locate.searching() && v.terminal);
    assert!(v.directory.is_root());
    assert_eq!(v.list_operation, old_page);
    v.execute_pending(&mut files);
    assert!(!v.locate.searching() && v.single && !v.terminal);
    assert_eq!(v.focus, Focus::Files);
    assert_eq!(v.directory.as_str(), "/data/many");
    assert_eq!(v.page.as_ref().unwrap().entries.len(), 1);
    assert_eq!((v.file_row, v.file_scroll), (0, 0));
    assert_eq!(
        v.selected_entry().unwrap().reference.path.as_str(),
        "/data/many/p200.txt"
    );
    assert_eq!(v.file_detail_operation(), source);
    click(&mut v, Focus::FileDetails, 0);
    settle(&mut v, &mut files);
    assert!(
        matches!(&v.details.as_ref().unwrap().result, Ok(shell::Output::Explanation{record,..}) if Some(record.id)==source)
    );
    click(&mut v, Focus::CloseDetails, 0);
    click(&mut v, Focus::Panels, 0);
    command(&mut v, &mut files, "ls --next");
    assert!(
        matches!(&v.results.back().unwrap().reply.result, Ok(shell::Output::Files(p)) if p.entries.len()==1 && p.entries[0].name=="p200.txt")
    );
}

#[test]
fn deleted_renamed_and_recreated_targets_preserve_the_file_pane_and_snapshot() {
    let (mut disk, layout) = with_directories(&["docs"]);
    seed_files(
        &mut disk,
        &layout,
        &[("keep.txt", b"keep"), ("docs/x.txt", b"same")],
    );
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([2; 16])).unwrap();
    let root = Path::root();
    let mut v = view();
    settle(&mut v, &mut files);
    click(&mut v, Focus::Files, 1);
    command(&mut v, &mut files, "ls docs");
    click(&mut v, Focus::Details, 0);
    settle(&mut v, &mut files);
    let before = v.list_operation;
    let source = v.results.back().unwrap().reply.operation_id;
    let mutations = [
        Request::CreateText {
            path: "docs/other",
            text: "u",
        },
        Request::Rename {
            source: "docs/x.txt",
            destination: "docs/new.txt",
            reference: None,
        },
        Request::CreateText {
            path: "docs/x.txt",
            text: "same",
        },
        Request::Remove {
            path: "docs/x.txt",
            reference: None,
        },
        Request::CreateText {
            path: "docs/x.txt",
            text: "same",
        },
    ];
    for (i, request) in mutations.into_iter().enumerate() {
        files.execute(&root, request).unwrap().result.unwrap();
        let generation = files.generation();
        locate(&mut v, &mut files);
        if i == 1 || i == 3 {
            assert!(matches!(v.locate.feedback, Some(Feedback::Missing(_))));
        } else {
            assert!(matches!(v.locate.feedback, Some(Feedback::Stale)));
        }
        assert_eq!(files.generation(), generation);
        assert_eq!(v.focus, Focus::Locate);
        assert_eq!(v.list_operation, before);
        assert_eq!(v.selected_entry().unwrap().name, "keep.txt");
        assert!(
            matches!(&v.details.as_ref().unwrap().result,Ok(shell::Output::Explanation{record,..}) if Some(record.id)==source)
        );
        assert!(
            matches!(&v.results.back().unwrap().reply.result, Ok(shell::Output::Files(p)) if p.entries.len()==1 && p.entries[0].name=="x.txt")
        );
    }
    command(&mut v, &mut files, "ls docs");
    assert!(v.details.is_some());
    locate(&mut v, &mut files);
    assert_eq!(v.focus, Focus::Files);
    assert!(v.details.is_none());
}

#[test]
fn in_progress_locate_stops_on_result_change_clear_and_generation_change() {
    let (mut disk, layout) = many_files();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([4; 16])).unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    command(&mut v, &mut files, "ls many");
    command(&mut v, &mut files, "ls --next");
    click(&mut v, Focus::Locate, 0);
    v.execute_pending(&mut files);
    click(&mut v, Focus::PreviousResult, 0);
    assert!(!v.locate.searching());
    click(&mut v, Focus::NextResult, 0);
    click(&mut v, Focus::Locate, 0);
    v.execute_pending(&mut files);
    files
        .execute(
            &Path::root(),
            Request::CreateText {
                path: "many/new",
                text: "x",
            },
        )
        .unwrap()
        .result
        .unwrap();
    v.execute_pending(&mut files);
    assert!(matches!(v.locate.feedback, Some(Feedback::Stale)));
    assert!(v.directory.is_root());
    click(&mut v, Focus::Locate, 0);
    v.execute_pending(&mut files);
    command(&mut v, &mut files, "clear");
    assert!(!v.pending() && v.results.is_empty() && !v.visible(Focus::Locate));
    assert!(v.directory.is_root());
}

#[test]
fn mutation_results_locate_only_the_target_and_resolve_fat_aliases() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([5; 16])).unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    for (line, name) in [
        ("mkdir docs", "docs"),
        ("write 'docs/Long File Name.bin' abc", "Long File Name.bin"),
        (
            "write --overwrite docs/LONGFI~1.BIN ABC",
            "Long File Name.bin",
        ),
        ("cp 'docs/Long File Name.bin' docs/copy", "copy"),
        ("mv docs/copy /data/renamed", "renamed"),
    ] {
        command(&mut v, &mut files, line);
        settle(&mut v, &mut files);
        locate(&mut v, &mut files);
        assert_eq!(v.focus, Focus::Files, "{line}: {:?}", v.locate.feedback);
        assert_eq!(v.selected_entry().unwrap().name, name);
        assert_eq!(
            v.file_detail_operation(),
            v.results.back().unwrap().reply.operation_id
        );
    }
    for line in [
        "rm renamed",
        "pwd",
        "ls docs/missing",
        "preview 'docs/Long File Name.bin'",
    ] {
        command(&mut v, &mut files, line);
        assert!(!v.visible(Focus::Locate), "{line}");
    }
}

#[test]
fn keyboard_reaches_records_beyond_the_display_cap_and_release_is_bound_to_its_result() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([9; 16])).unwrap();
    let prefix = "a".repeat(175);
    for i in 0..65 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("{prefix}{i:02}"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    let mut v = View::new(Geometry::new(320, 240).unwrap());
    settle(&mut v, &mut files);
    command(&mut v, &mut files, "ls");
    command(&mut v, &mut files, "ls");
    assert!(v.output_text().truncated);
    click(&mut v, Focus::Record, 0);
    for _ in 0..64 {
        key(&mut v, KeyCode::ArrowDown);
    }
    assert_eq!(v.locate_target().unwrap().name, format!("{prefix}64"));
    let l = Layout::new(&v);
    let button = l
        .controls
        .iter()
        .find(|(f, _)| *f == Focus::Locate)
        .unwrap()
        .1;
    v.pointer = button.top_left + Point::new(2, 2);
    v.event(Event::PointerButton { down: true });
    for _ in 0..FOCUS.len() {
        if v.focus == Focus::PreviousResult {
            break;
        }
        key(&mut v, KeyCode::Tab);
    }
    assert_eq!(v.focus, Focus::PreviousResult);
    key(&mut v, KeyCode::Return);
    v.event(Event::PointerButton { down: false });
    assert!(!v.pending() && v.terminal);
    assert_eq!(v.locate.record, 0);
}

#[test]
fn foreign_references_skip_disk_lookup_and_read_errors_keep_the_query_id() {
    struct FailingLookup<B> {
        disk: B,
        lookups: usize,
    }
    impl<B: Backend> Backend for FailingLookup<B> {
        fn volume(&self) -> Result<VolumeInfo, crate::storage::gpt::Error> {
            self.disk.volume()
        }
        fn run(
            &mut self,
            path: &Path,
            request: BackendRequest<'_>,
            progress: &mut Progress,
        ) -> Result<Data, Cause> {
            if matches!(
                request,
                BackendRequest::List {
                    target_name: Some(_),
                    ..
                }
            ) {
                progress.enter(Stage::List, Status::Running);
                self.lookups += 1;
                return Err(if self.lookups == 1 {
                    Cause::Contract(Code::ResourceLimit)
                } else {
                    Cause::Fat(FatCause::UnexpectedEof)
                });
            }
            self.disk.run(path, request, progress)
        }
    }
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("a", b"a")]);
    let mut files = FileService::new(
        FailingLookup {
            disk: FatBackend::new(&mut disk, layout),
            lookups: 0,
        },
        BootId([1; 16]),
    )
    .unwrap();
    let mut v = view();
    settle(&mut v, &mut files);
    command(&mut v, &mut files, "ls");
    let original = v.file_detail_operation();
    locate(&mut v, &mut files);
    let Some(Feedback::Failed(Some(id), shell::Error::Service(e))) = &v.locate.feedback else {
        panic!("expected list error")
    };
    assert_eq!((e.stage, e.code), (Stage::List, Code::ResourceLimit));
    assert_eq!(*id, files.operations.iter().last().unwrap().id);
    assert_eq!(v.file_detail_operation(), original);
    assert_eq!(v.selected_entry().unwrap().name, "a");
    click(&mut v, Focus::Locate, 0);
    v.execute_pending(&mut files);
    assert_eq!(v.file_detail_operation(), original);
    let Some(Feedback::Failed(Some(id), shell::Error::Service(e))) = &v.locate.feedback else {
        panic!("expected disk read error")
    };
    assert_eq!(
        (e.stage, e.code, e.cause),
        (Stage::List, Code::Io, Cause::Fat(FatCause::UnexpectedEof))
    );
    assert_eq!(*id, files.operations.iter().last().unwrap().id);
    settle(&mut v, &mut files);
    locate(&mut v, &mut files);
    assert!(
        matches!(&v.locate.feedback, Some(Feedback::Failed(Some(_),shell::Error::Service(e))) if e.code == Code::Offline)
    );
    for different_boot in [true, false] {
        let (mut other, mut layout) = formatted();
        let boot = if different_boot {
            BootId([2; 16])
        } else {
            layout.data_guid = gpt_disk_io::gpt_disk_types::Guid::parse_or_panic(
                "f67fafc9-c4ca-40a3-b431-0bcda339004b",
            );
            BootId([1; 16])
        };
        let mut replacement = FileService::new(FatBackend::new(&mut other, layout), boot).unwrap();
        click(&mut v, Focus::Locate, 0);
        v.execute_pending(&mut replacement);
        assert!(matches!(v.locate.feedback, Some(Feedback::Foreign)));
        assert_eq!(replacement.operations.iter().count(), 0);
    }
}
