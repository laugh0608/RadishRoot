use super::*;
use alloc::{collections::BTreeMap, format, string::ToString, vec, vec::Vec};
use editor::{Edit, Editor};
use input::{Action, Input, InputError};
use parser::{Command, ParseError, parse};
mod queries;
mod state_queries;

#[test]
fn help_registry_matches_the_serial_acceptance_fixture() {
    let expected = include_str!("tests/help-commands.txt");
    assert_eq!(
        parser::COMMANDS.map(|command| command.name).as_slice(),
        expected.lines().collect::<Vec<_>>()
    );
}

#[test]
fn quoted_arguments_and_control_syntax_are_explicit() {
    assert_eq!(
        parse("write 'a b.txt' \"two words\\n\\\"quoted\\\"\""),
        Ok(Command::Write {
            path: "a b.txt".into(),
            text: "two words\n\"quoted\"".into()
        })
    );
    assert_eq!(
        parse("write empty.txt ''"),
        Ok(Command::Write {
            path: "empty.txt".into(),
            text: String::new()
        })
    );
    assert_eq!(
        parse("write '萝卜.txt' 'literal\\n'"),
        Ok(Command::Write {
            path: "萝卜.txt".into(),
            text: "literal\\n".into()
        })
    );
    for (line, error) in [
        ("", ParseError::Empty),
        ("write a \"bad", ParseError::Quote),
        ("write a \\q", ParseError::Escape),
        ("write a x;ls", ParseError::Operator),
        (
            "ls | cat",
            ParseError::Query(query::QueryError {
                stage: 2,
                code: query::QueryCode::UnsupportedTransform,
                token: "cat".into(),
            }),
        ),
        ("help extra", ParseError::Arguments),
        ("cd", ParseError::Arguments),
        ("pwd extra", ParseError::Arguments),
        ("mkdir", ParseError::Arguments),
        ("rm -r folder", ParseError::Arguments),
        ("mv a", ParseError::Arguments),
        ("cp --overwrite a", ParseError::Arguments),
        ("write --overwrite a", ParseError::Arguments),
        ("external", ParseError::UnknownCommand),
        ("cat a -1", ParseError::Number),
        ("cat a 18446744073709551616", ParseError::Number),
        ("explain 1", ParseError::Identity),
        ("help\nwrite a x", ParseError::Control),
    ] {
        assert_eq!(parse(line), Err(error), "{line}");
    }
    assert_eq!(parse(&"x".repeat(4097)), Err(ParseError::Length));
    assert_eq!(parse("help a b c d e f g h"), Err(ParseError::Arguments));
}

#[test]
fn cp_and_write_require_explicit_overwrite_and_both_return_structured_results() {
    use crate::services::{fat::FatBackend, tests::formatted};

    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    shell
        .execute("write 'source name.txt' payload", &mut files)
        .unwrap()
        .result
        .unwrap();
    let first = shell
        .execute("cp 'source name.txt' 'copied name.txt'", &mut files)
        .unwrap();
    assert!(matches!(
        first.result,
        Ok(Output::Copied {
            bytes: 7,
            overwritten: false,
            ..
        })
    ));
    for line in [
        "write 'copied name.txt' ignored",
        "cp 'source name.txt' 'copied name.txt'",
    ] {
        assert!(matches!(
            shell.execute(line, &mut files).unwrap().result,
            Err(Error::Service(SystemError {
                code: Code::AlreadyExists,
                ..
            }))
        ));
    }
    let replaced = shell
        .execute("write --overwrite 'copied name.txt' x", &mut files)
        .unwrap();
    assert!(
        matches!(replaced.result, Ok(Output::Overwritten(reference)) if reference.path.as_str() == "/data/copied name.txt")
    );
    assert!(
        matches!(shell.execute("cat 'copied name.txt'",&mut files).unwrap().result,
        Ok(Output::Bytes {bytes,eof:true,..}) if bytes == b"x")
    );
    assert!(matches!(
        shell
            .execute("write --overwrite missing.txt x", &mut files)
            .unwrap()
            .result,
        Err(Error::Service(SystemError {
            code: Code::NotFound,
            stage: Stage::Truncate,
            ..
        }))
    ));
    let copied = shell
        .execute(
            "cp --overwrite 'source name.txt' 'copied name.txt'",
            &mut files,
        )
        .unwrap();
    let mut json = String::new();
    render::reply(&mut json, &copied).unwrap();
    assert!(json.contains(
        r#""kind":"copied","bytes":7,"overwritten":true,"source":"/data/source name.txt""#
    ));
    assert!(matches!(
        copied.result,
        Ok(Output::Copied {
            bytes: 7,
            overwritten: true,
            ..
        })
    ));
    assert!(
        matches!(shell.execute("cat 'copied name.txt'",&mut files).unwrap().result,
        Ok(Output::Bytes {bytes,eof:true,..}) if bytes == b"payload")
    );
}

#[test]
fn diagnose_export_snapshots_before_write_and_requires_explicit_overwrite() {
    use crate::services::{fat::FatBackend, tests::formatted};

    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    shell
        .execute("write secret.txt hidden-value", &mut files)
        .unwrap();
    let boot = format!("{:032x}", u128::from_be_bytes([1; 16]));

    let first = shell
        .execute("diagnose export report.json", &mut files)
        .unwrap();
    assert!(
        matches!(first.result, Ok(Output::Created(reference)) if reference.path.as_str() == "/data/report.json")
    );
    let export_id = first.operation_id.unwrap();
    assert_eq!(export_id.sequence, 2);
    let contents = shell.execute("cat report.json", &mut files).unwrap();
    let Output::Bytes {
        bytes, eof: true, ..
    } = contents.result.unwrap()
    else {
        panic!("diagnostic export should be readable");
    };
    let json = String::from_utf8(bytes).unwrap();
    assert!(json.starts_with(r#"{"schema":{"name":"radishroot.diagnostic","version":1}"#));
    assert!(json.contains(&format!(r#""export_operation_id":"{boot}:2""#)));
    assert!(json.contains(r#""request_kind":"CreateText""#));
    assert!(!json.contains("hidden-value"));
    assert!(json.contains(r#""contents_included":false"#));

    let conflict = shell
        .execute("diagnose export report.json", &mut files)
        .unwrap();
    assert!(matches!(
        conflict.result,
        Err(Error::Service(SystemError {
            code: Code::AlreadyExists,
            ..
        }))
    ));
    let replaced = shell
        .execute("diagnose export --overwrite report.json", &mut files)
        .unwrap();
    assert!(matches!(replaced.result, Ok(Output::Overwritten(_))));

    let focused = shell
        .execute(
            &format!("diagnose export focused.json {boot}:1"),
            &mut files,
        )
        .unwrap();
    assert!(focused.result.is_ok());
    let focused_file = shell.execute("cat focused.json", &mut files).unwrap();
    let Output::Bytes { bytes, .. } = focused_file.result.unwrap() else {
        panic!("focused diagnostic export should be readable");
    };
    let focused_json = String::from_utf8(bytes).unwrap();
    assert!(focused_json.contains(&format!(r#""focus_operation_id":"{boot}:1""#)));

    let foreign = shell
        .execute(
            "diagnose export foreign.json 02020202020202020202020202020202:1",
            &mut files,
        )
        .unwrap();
    assert_eq!(foreign.result.err(), Some(Error::ForeignBoot));
}

#[test]
fn mv_renames_files_across_directories_without_overwriting_fat_aliases() {
    use crate::services::{fat::FatBackend, tests::with_directories};

    let (mut disk, mut layout) = with_directories(&["left", "right"]);
    {
        let mut files =
            FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
        let mut shell = Shell::new();
        shell
            .execute("cd left", &mut files)
            .unwrap()
            .result
            .unwrap();
        shell
            .execute("write 'Long File Name.txt' original", &mut files)
            .unwrap()
            .result
            .unwrap();
        shell
            .execute("write ../right/occupied.txt existing", &mut files)
            .unwrap()
            .result
            .unwrap();
        for (line, code, stage) in [
            (
                "mv 'Long File Name.txt' 'LONG FILE NAME.TXT'",
                Code::AlreadyExists,
                Stage::Rename,
            ),
            (
                "mv 'Long File Name.txt' LONGFI~1.TXT",
                Code::AlreadyExists,
                Stage::Rename,
            ),
            (
                "mv 'Long File Name.txt' ../right/occupied.txt",
                Code::AlreadyExists,
                Stage::Rename,
            ),
            ("mv . ../right/new.txt", Code::WrongKind, Stage::Rename),
            ("mv missing missing", Code::NotFound, Stage::Rename),
            (
                "mv 'Long File Name.txt' ../absent/new.txt",
                Code::NotFound,
                Stage::Rename,
            ),
            (
                "mv 'Long File Name.txt' ../../escape",
                Code::InvalidPath,
                Stage::Validate,
            ),
            (
                "mv /other/entry new.txt",
                Code::InvalidPath,
                Stage::Validate,
            ),
        ] {
            let reply = shell.execute(line, &mut files).unwrap();
            assert!(
                matches!(reply.result, Err(Error::Service(error))
                if (error.code, error.stage, error.partial_effect) == (code, stage, PartialEffect::default())),
                "{line}"
            );
            assert_eq!(files.generation(), 2);
        }
        assert!(
            matches!(shell.execute("cat 'Long File Name.txt'", &mut files).unwrap().result,
            Ok(Output::Bytes {bytes,..}) if bytes == b"original")
        );
        for (line, from, to) in [
            (
                "mv 'Long File Name.txt' 'Renamed file.txt'",
                "/data/left/Long File Name.txt",
                "/data/left/Renamed file.txt",
            ),
            (
                "mv 'Renamed file.txt' '../right/Moved file.txt'",
                "/data/left/Renamed file.txt",
                "/data/right/Moved file.txt",
            ),
        ] {
            let reply = shell.execute(line, &mut files).unwrap();
            let mut json = String::new();
            render::reply(&mut json, &reply).unwrap();
            assert!(json.contains(&format!(r#""kind":"renamed","source":"{from}""#)));
            assert!(
                matches!(reply.result, Ok(Output::Renamed { source, target })
                if source.as_str() == from && target.path.as_str() == to && target.generation == files.generation())
            );
            let change = files.changes.iter().last().unwrap();
            assert_eq!(change.request_kind, RequestKind::Rename);
            assert_eq!(change.operation_id, reply.operation_id.unwrap());
            assert_eq!(change.rename_source.as_ref().unwrap().as_str(), from);
            assert_eq!(change.target.as_str(), to);
            let record = files.operations.iter().last().unwrap();
            assert!(record.partial_effect.persistence_confirmed);
            assert_eq!(record.source.as_ref(), change.rename_source.as_ref());
        }
    }
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([2; 16])).unwrap();
    let mut shell = Shell::new();
    assert!(
        matches!(shell.execute("ls left", &mut files).unwrap().result, Ok(Output::Files(p)) if p.entries.is_empty())
    );
    for (line, expected) in [
        ("cat 'right/Moved file.txt'", b"original".as_slice()),
        ("cat right/occupied.txt", b"existing"),
    ] {
        assert!(
            matches!(shell.execute(line, &mut files).unwrap().result, Ok(Output::Bytes {bytes,..}) if bytes == expected)
        );
    }
    assert!(matches!(
        shell
            .execute("mv 'right/Moved file.txt' other.txt", &mut files)
            .unwrap()
            .result,
        Err(Error::Service(SystemError {
            code: Code::ReadOnly,
            stage: Stage::Validate,
            ..
        }))
    ));
    assert_eq!(files.generation(), 0);
}

#[test]
fn directory_mutations_use_fat_and_reject_without_modifying_existing_objects() {
    use crate::services::{fat::FatBackend, tests::with_directories};

    let (mut disk, mut layout) = with_directories(&["Work"]);
    let mut shell = Shell::new();
    {
        let mut files =
            FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
        shell
            .execute("cd Work", &mut files)
            .unwrap()
            .result
            .unwrap();
        let created = shell.execute("mkdir 'New folder'", &mut files).unwrap();
        assert!(
            matches!(created.result, Ok(Output::Created(r)) if r.path.as_str() == "/data/Work/New folder")
        );
        let creation = files.operations.iter().last().unwrap();
        assert_eq!(creation.id, created.operation_id.unwrap());
        assert_eq!(creation.request_kind, RequestKind::CreateDirectory);
        assert!(creation.partial_effect.persistence_confirmed);
        shell
            .execute("write 'New folder/kept.txt' keep", &mut files)
            .unwrap()
            .result
            .unwrap();

        for (line, code, stage) in [
            ("mkdir 'new FOLDER'", Code::AlreadyExists, Stage::Create),
            (
                "mkdir 'New folder/kept.txt'",
                Code::AlreadyExists,
                Stage::Create,
            ),
            ("mkdir absent/child", Code::NotFound, Stage::Create),
            ("mkdir ../../escape", Code::InvalidPath, Stage::Validate),
            ("rm /data", Code::RootDirectory, Stage::Validate),
            ("rm ../../escape", Code::InvalidPath, Stage::Validate),
            ("rm 'New folder'", Code::DirectoryNotEmpty, Stage::Remove),
            ("rm absent", Code::NotFound, Stage::Remove),
        ] {
            let reply = shell.execute(line, &mut files).unwrap();
            assert!(
                matches!(reply.result, Err(Error::Service(error))
                if (error.code, error.stage, error.partial_effect) == (code, stage, PartialEffect::default())),
                "{line}"
            );
            assert_eq!(files.generation(), 2);
            assert_eq!(files.volume().unwrap().mount_state, MountState::Ready);
        }
        assert!(
            matches!(shell.execute("cat 'New folder/kept.txt'", &mut files).unwrap().result,
            Ok(Output::Bytes {bytes,..}) if bytes == b"keep")
        );
        for (line, target) in [
            ("rm 'New folder/kept.txt'", "/data/Work/New folder/kept.txt"),
            ("rm 'New folder'", "/data/Work/New folder"),
        ] {
            let removed = shell.execute(line, &mut files).unwrap();
            let mut json = String::new();
            render::reply(&mut json, &removed).unwrap();
            assert!(json.contains(&format!(
                r#""output":{{"kind":"removed","path":"{target}"}}"#
            )));
            assert!(matches!(removed.result, Ok(Output::Removed(path)) if path.as_str() == target));
            let event = files.changes.iter().last().unwrap();
            assert_eq!(event.request_kind, RequestKind::Remove);
            assert_eq!(event.operation_id, removed.operation_id.unwrap());
        }
    }
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([2; 16])).unwrap();
    let mut shell = Shell::new();
    shell
        .execute("cd Work", &mut files)
        .unwrap()
        .result
        .unwrap();
    assert!(
        matches!(shell.execute("ls", &mut files).unwrap().result, Ok(Output::Files(page)) if page.entries.is_empty())
    );
    for line in ["mkdir fresh", "rm ."] {
        assert!(matches!(
            shell.execute(line, &mut files).unwrap().result,
            Err(Error::Service(SystemError {
                code: Code::ReadOnly,
                stage: Stage::Validate,
                ..
            }))
        ));
    }
    assert_eq!(files.generation(), 0);
}

#[test]
fn directory_commands_validate_fat_and_keep_pagination_after_failed_cd() {
    use crate::services::{fat::FatBackend, tests::with_directories};

    let (mut disk, layout) = with_directories(&["Project Files", "Project Files/empty"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    let reply = shell.execute("pwd", &mut files).unwrap();
    assert!(reply.operation_id.is_none());
    assert!(matches!(reply.result, Ok(Output::Directory(path)) if path.is_root()));
    let reply = shell.execute("cd 'Project Files'", &mut files).unwrap();
    assert!(reply.operation_id.is_some());
    assert!(
        matches!(reply.result, Ok(Output::Directory(path)) if path.as_str() == "/data/Project Files")
    );

    for i in 0..200 {
        assert!(matches!(
            shell.execute(&format!("write f{i:02}.txt x"), &mut files).unwrap().result,
            Ok(Output::Created(reference)) if reference.path.as_str() == format!("/data/Project Files/f{i:02}.txt")
        ));
    }
    let reply = shell.execute("ls", &mut files).unwrap();
    assert!(
        matches!(reply.result, Ok(Output::Files(page)) if page.entries[0].name == "empty" && page.next.is_some())
    );
    for (line, code) in [
        ("cd absent", Code::NotFound),
        ("cd f00.txt", Code::WrongKind),
        ("cd ../../outside", Code::InvalidPath),
    ] {
        let reply = shell.execute(line, &mut files).unwrap();
        assert!(matches!(reply.result, Err(Error::Service(error)) if error.code == code));
        assert_eq!(
            files.operations.iter().last().unwrap().id,
            reply.operation_id.unwrap()
        );
        assert_eq!(shell.directory().as_str(), "/data/Project Files");
    }
    assert!(matches!(
        shell.execute("ls --next", &mut files).unwrap().result,
        Ok(Output::Files(page)) if page.entries.len() == 1 && page.entries[0].name == "f199.txt"
    ));
    shell.execute("ls", &mut files).unwrap().result.unwrap();
    shell
        .execute("cd empty", &mut files)
        .unwrap()
        .result
        .unwrap();
    assert!(matches!(
        shell.execute("ls --next", &mut files).unwrap().result,
        Err(Error::NoNextPage)
    ));
    let reply = shell.execute("pwd", &mut files).unwrap();
    let mut json = String::new();
    render::reply(&mut json, &reply).unwrap();
    assert!(json.contains(r#""output":{"kind":"directory","path":"/data/Project Files/empty"}"#));
    assert!(
        matches!(shell.execute("cd ../..", &mut files).unwrap().result, Ok(Output::Directory(path)) if path.is_root())
    );
}
#[test]
fn editor_uses_unicode_boundaries_and_restores_draft() {
    let mut shell = Shell::new();
    let mut files = service(false, false);
    let mut e = Editor::new();
    for c in "a萝b".chars() {
        e.apply(Edit::Insert(c)).unwrap();
    }
    e.apply(Edit::Left).unwrap();
    e.apply(Edit::Backspace).unwrap();
    assert_eq!((e.text(), e.cursor()), ("ab", 1));
    e.apply(Edit::Insert('卜')).unwrap();
    e.apply(Edit::Home).unwrap();
    e.apply(Edit::Delete).unwrap();
    let submitted = e.apply(Edit::Submit).unwrap().unwrap();
    assert_eq!(submitted, "卜b");
    shell.execute(&submitted, &mut files).unwrap();
    for c in "draft".chars() {
        e.apply(Edit::Insert(c)).unwrap();
    }
    e.apply(Edit::Left).unwrap();
    e.recall(editor::Recall::Previous, shell.history());
    assert_eq!(e.text(), "卜b");
    e.apply(Edit::Backspace).unwrap();
    assert_eq!(shell.history().get(0), Some((1, "卜b")));
    e.recall(editor::Recall::Next, shell.history());
    assert_eq!((e.text(), e.cursor()), ("draft", 4));
    e.apply(Edit::Cancel).unwrap();
    for _ in 0..LINE_BYTES {
        e.apply(Edit::Insert('a')).unwrap();
    }
    assert_eq!(e.apply(Edit::Insert('萝')), Err(editor::Error::Capacity));
    assert_eq!(e.text().len(), LINE_BYTES);
}
#[test]
fn growing_recalled_input_and_its_draft_stay_within_4_kib_each() {
    let mut shell = Shell::new();
    let mut files = service(false, false);
    let original = "x".repeat(3000);
    shell.execute(&original, &mut files).unwrap();
    let mut editor = Editor::new();
    for _ in 0..4095 {
        editor.apply(Edit::Insert('d')).unwrap();
    }
    editor.recall(editor::Recall::Previous, shell.history());
    for _ in 3000..4096 {
        editor.apply(Edit::Insert('a')).unwrap();
    }
    editor.recall(editor::Recall::Next, shell.history());
    let draft = editor.apply(Edit::Submit).unwrap().unwrap();
    assert_eq!(draft, "d".repeat(4095));
    assert!(draft.capacity() <= 4096);
    editor.recall(editor::Recall::Previous, shell.history());
    editor.apply(Edit::Insert('界')).unwrap();
    let edited = editor.apply(Edit::Submit).unwrap().unwrap();
    assert_eq!(edited, format!("{original}界"));
    assert!(edited.capacity() <= 4096);
}

#[test]
fn exhausted_command_ids_do_not_append_or_execute() {
    let mut shell = Shell::new();
    let mut files = service(false, false);
    shell.next_command = u64::MAX - 1;
    let reply = shell.execute("help", &mut files).unwrap();
    assert_eq!(reply.command_id, u64::MAX - 1);
    assert!(matches!(
        shell.execute("write lost x", &mut files),
        Err(Code::IdentityExhausted)
    ));
    assert_eq!(shell.history().len(), 1);
    assert_eq!(shell.history().get(0), Some((u64::MAX - 1, "help")));
    assert_eq!(files.operations.iter().count(), 0);
}

#[test]
fn uart_rejects_damaged_lines_and_recovers_without_submitting_suffix() {
    let shell = Shell::new();
    let mut input = Input::new();
    let mut submitted = Vec::new();
    for b in b"write a x\xffbad\r\nhelp\r\n" {
        if let Action::Submitted(s) = input.receive(*b, shell.history()) {
            submitted.push(s)
        }
    }
    assert_eq!(submitted, vec!["help"]);
    for b in "write '萝卜.txt' hi".bytes() {
        input.receive(b, shell.history());
    }
    assert!(
        matches!(input.receive(b'\n', shell.history()),Action::Submitted(s) if s=="write '萝卜.txt' hi")
    );
    for b in b"helx\x1b[D\x1b[3~p\r" {
        if let Action::Submitted(s) = input.receive(*b, shell.history()) {
            assert_eq!(s, "help");
        }
    }
    for b in b"bad\x1b" {
        input.receive(*b, shell.history());
    }
    input.escape_timeout();
    assert!(input.editor.text().is_empty());
    input.receive(0xe0, shell.history());
    input.receive(0x80, shell.history());
    assert!(matches!(
        input.receive(0x80, shell.history()),
        Action::Rejected(InputError::Utf8)
    ));
    assert!(!matches!(
        input.receive(b'\n', shell.history()),
        Action::Submitted(_)
    ));
    for _ in 0..LINE_BYTES {
        input.receive(b'a', shell.history());
    }
    assert!(matches!(
        input.receive(b'b', shell.history()),
        Action::Rejected(InputError::Capacity)
    ));
    assert!(!matches!(
        input.receive(b'\n', shell.history()),
        Action::Submitted(_)
    ));
    input.receive(b'x', shell.history());
    input.transport_error();
    assert!(!matches!(
        input.receive(b'\n', shell.history()),
        Action::Submitted(_)
    ));
}
struct Memory {
    data: BTreeMap<String, Vec<u8>>,
    readonly: bool,
    fail: bool,
    calls: alloc::rc::Rc<core::cell::Cell<usize>>,
}
impl Backend for Memory {
    fn volume(&self) -> Result<VolumeInfo, crate::storage::gpt::Error> {
        Ok(VolumeInfo {
            id: VolumeId([2; 16]),
            capacity_bytes: 1024 * 1024,
            read_only: self.readonly,
            flush_support: true,
            mount_state: MountState::Unchecked,
            gpt_primary_issue: None,
            gpt_backup_issue: None,
        })
    }
    fn run(
        &mut self,
        path: &Path,
        request: BackendRequest<'_>,
        p: &mut Progress,
    ) -> Result<Data, Cause> {
        self.calls.set(self.calls.get() + 1);
        p.enter(Stage::Mount, Status::Running);
        p.mounted = true;
        p.completed();
        match request {
            BackendRequest::Sync
            | BackendRequest::CreateDirectory
            | BackendRequest::Remove
            | BackendRequest::Rename { .. }
            | BackendRequest::Copy { .. }
            | BackendRequest::OverwriteText(_)
            | BackendRequest::LookupFile => Err(Cause::Contract(Code::InvalidArgument)),
            BackendRequest::List {
                offset,
                target_name,
            } => {
                p.enter(Stage::List, Status::Running);
                let entries = self
                    .data
                    .iter()
                    .skip(offset as usize)
                    .take(PAGE_SIZE)
                    .map(|(name, b)| RawEntry {
                        name: name.clone(),
                        kind: FileKind::File,
                        size_bytes: Some(b.len() as u64),
                    })
                    .collect::<Vec<_>>();
                Ok(Data::List {
                    matched: entries
                        .iter()
                        .position(|e| Some(e.name.as_str()) == target_name),
                    entries,
                    next: if self.data.len() > offset as usize + PAGE_SIZE {
                        Some(offset + PAGE_SIZE as u32)
                    } else {
                        None
                    },
                })
            }
            BackendRequest::Read { offset, limit } => {
                p.enter(Stage::Read, Status::Running);
                let bytes = self
                    .data
                    .get(path.relative())
                    .ok_or(Cause::Contract(Code::NotFound))?;
                let n = usize::try_from(offset).unwrap();
                if n > bytes.len() {
                    return Err(Cause::Contract(Code::InvalidArgument));
                }
                let end = (n + limit).min(bytes.len());
                Ok(Data::Read {
                    bytes: bytes[n..end].to_vec(),
                    eof: end == bytes.len(),
                })
            }
            BackendRequest::CreateText(text) => {
                p.enter(Stage::Create, Status::Running);
                if self.data.contains_key(path.relative()) {
                    return Err(Cause::Contract(Code::AlreadyExists));
                }
                self.data
                    .insert(path.relative().into(), text.as_bytes().to_vec());
                p.record.partial_effect = PartialEffect {
                    target_truncated: false,
                    created: true,
                    written_bytes: text.len(),
                    may_have_changed: true,
                    persistence_confirmed: false,
                    target_state: None,
                };
                p.completed();
                p.enter(Stage::Write, Status::Running);
                p.completed();
                for stage in [
                    Stage::FileSync,
                    Stage::VolumeSync,
                    Stage::Unmount,
                    Stage::DeviceFlush,
                ] {
                    p.enter(stage, Status::Flushing);
                    if self.fail && stage == Stage::FileSync {
                        return Err(Cause::Contract(Code::Io));
                    }
                    p.completed();
                }
                p.record.partial_effect.persistence_confirmed = true;
                Ok(Data::Created)
            }
        }
    }
}
fn service(readonly: bool, fail: bool) -> FileService<Memory> {
    service_with_calls(readonly, fail, Default::default())
}
fn service_with_calls(
    readonly: bool,
    fail: bool,
    calls: alloc::rc::Rc<core::cell::Cell<usize>>,
) -> FileService<Memory> {
    FileService::new(
        Memory {
            data: BTreeMap::new(),
            readonly,
            fail,
            calls,
        },
        BootId([1; 16]),
    )
    .unwrap()
}
#[test]
fn bad_commands_have_no_service_operations_and_conflict_details_share_the_id() {
    let mut files = service(false, false);
    let mut shell = Shell::new();
    for line in [
        "write path",
        "write a x | ls",
        "write a \"bad",
        "cat a invalid",
    ] {
        assert!(matches!(
            shell.execute(line, &mut files).unwrap().result,
            Err(Error::Parse(_))
        ));
    }
    assert_eq!(files.operations.iter().count(), 0);
    let r = shell
        .execute("write 'a b.txt' 'hello world'", &mut files)
        .unwrap();
    let id = r.operation_id.unwrap();
    assert!(matches!(r.result, Ok(Output::Created(_))));
    assert_eq!(id.sequence, 1);
    let r = shell.execute("write 'a b.txt' again", &mut files).unwrap();
    let conflict = r.operation_id.unwrap();
    assert!(matches!(
        r.result,
        Err(Error::Service(SystemError {
            code: Code::AlreadyExists,
            ..
        }))
    ));
    for (op, status) in [(id, Status::Succeeded), (conflict, Status::Failed)] {
        let r = shell
            .execute(
                &format!(
                    "explain {:032x}:{}",
                    u128::from_be_bytes(op.boot.0),
                    op.sequence
                ),
                &mut files,
            )
            .unwrap();
        assert!(r.operation_id.is_none());
        let Output::Explanation { record, events, .. } = r.result.unwrap() else {
            panic!()
        };
        assert_eq!(record.id, op);
        assert_eq!(record.status, status);
        assert_eq!(events.last().unwrap().status, status);
    }
    assert_eq!(files.operations.iter().count(), 2);
    let read = shell.execute("cat 'a b.txt'", &mut files).unwrap();
    assert!(
        matches!(read.result,Ok(Output::Bytes{bytes,eof:true,offset:0})if bytes==b"hello world")
    );
}
#[test]
fn partial_failure_explanation_keeps_original_effect_and_stale_pages_are_rejected() {
    let mut files = service(false, true);
    let mut shell = Shell::new();
    let r = shell.execute("write a payload", &mut files).unwrap();
    let id = r.operation_id.unwrap();
    let r = shell
        .execute(
            &format!(
                "explain {:032x}:{}",
                u128::from_be_bytes(id.boot.0),
                id.sequence
            ),
            &mut files,
        )
        .unwrap();
    let Output::Explanation { record, .. } = r.result.unwrap() else {
        panic!()
    };
    assert_eq!(record.stage, Stage::FileSync);
    assert_eq!(record.partial_effect.written_bytes, 7);
    assert!(!record.partial_effect.persistence_confirmed);
    assert_eq!(record.error.unwrap().code, Code::Io);
    let mut files = service(false, false);
    let mut shell = Shell::new();
    for i in 0..202 {
        shell
            .execute(&format!("write f{i:02} data"), &mut files)
            .unwrap();
    }
    let r = shell.execute("ls", &mut files).unwrap();
    assert!(
        matches!(r.result,Ok(Output::Files(ListPage{entries,next:Some(_),..}))if entries.len()==200)
    );
    shell.execute("write new data", &mut files).unwrap();
    assert!(matches!(
        shell.execute("ls --next", &mut files).unwrap().result,
        Err(Error::Service(SystemError {
            code: Code::StaleReference,
            ..
        }))
    ));
    shell.execute("ls", &mut files).unwrap();
    assert!(
        matches!(shell.execute("ls --next",&mut files).unwrap().result,Ok(Output::Files(ListPage{entries,next:None,..}))if entries.len()==3)
    );
    while files.operations.iter().len() < 256 {
        shell
            .execute("cat f00", &mut files)
            .unwrap()
            .result
            .unwrap();
    }
    shell
        .execute("cat f00", &mut files)
        .unwrap()
        .result
        .unwrap();
    let r = shell.execute("operations", &mut files).unwrap();
    assert!(matches!(r.result,Ok(Output::Operations{records,evicted:1})if records.len()==256));
    let prefix = format!("{:032x}", u128::from_be_bytes([1; 16]));
    assert!(matches!(
        shell
            .execute(&format!("explain {prefix}:1"), &mut files)
            .unwrap()
            .result,
        Err(Error::OperationEvicted { evicted: 1 })
    ));
    assert!(matches!(
        shell
            .execute(&format!("inspect operation {prefix}:258"), &mut files)
            .unwrap()
            .result,
        Err(Error::OperationUnavailable { evicted: 1 })
    ));
    assert_eq!(
        shell
            .execute("explain 02020202020202020202020202020202:1", &mut files)
            .unwrap()
            .result
            .err(),
        Some(Error::ForeignBoot)
    );
}
#[test]
fn rendered_results_escape_untrusted_text_and_keep_byte_types() {
    let r = Reply {
        command_id: 7,
        operation_id: None,
        result: Ok(Output::Bytes {
            bytes: b"\"\nRR:CONSOLE:REPLY \\".to_vec(),
            eof: false,
            offset: 4,
        }),
    };
    let mut s = String::new();
    render::reply(&mut s, &r).unwrap();
    assert_eq!(s,"{\"schema\":\"radishroot.command.v1\",\"command_id\":7,\"operation_id\":null,\"ok\":true,\"output\":{\"kind\":\"bytes\",\"offset\":4,\"length\":20,\"eof\":false,\"hex\":\"220a52523a434f4e534f4c453a5245504c59205c\",\"text\":\"\\\"\\nRR:CONSOLE:REPLY \\\\\"}}".to_string());
}

#[test]
fn preview_classifies_real_fat_prefixes_without_changing_cat_or_the_volume() {
    use crate::services::{
        fat::FatBackend,
        tests::{formatted, seed_files},
    };

    let (mut disk, mut layout) = formatted();
    let mut exact = vec![b'a'; 65_533];
    exact.extend_from_slice("中".as_bytes());
    let mut split = vec![b'a'; 65_534];
    split.extend_from_slice("中文".as_bytes());
    seed_files(
        &mut disk,
        &layout,
        &[
            ("短 文.txt", "第一行\r\nvalue\tend".as_bytes()),
            ("empty.txt", b""),
            ("exact.txt", &exact),
            ("split.txt", &split),
            ("binary.txt", b"ascii\x00tail"),
            ("invalid.txt", b"text\xff"),
            ("incomplete.txt", b"text\xe4\xb8"),
        ],
    );
    layout.data_readonly = true;
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    for (path, expected) in [
        ("'短 文.txt'", Some("第一行\r\nvalue\tend")),
        ("empty.txt", Some("")),
    ] {
        let reply = shell
            .execute(&format!("preview {path}"), &mut files)
            .unwrap();
        let Ok(Output::Preview(preview)) = &reply.result else {
            panic!()
        };
        assert_eq!(preview.kind(), PreviewKind::Text);
        assert_eq!(preview.text(), expected);
        assert!(!preview.truncated);
        let mut json = String::new();
        render::reply(&mut json, &reply).unwrap();
        if path == "'短 文.txt'" {
            assert!(json.contains(r#""text":"第一行\r\nvalue\tend""#));
            assert_eq!(
                files
                    .operations
                    .iter()
                    .last()
                    .unwrap()
                    .target
                    .as_ref()
                    .unwrap()
                    .as_str(),
                "/data/短 文.txt"
            );
        }
    }
    for (path, kind) in [
        ("binary.txt", PreviewKind::Binary),
        ("invalid.txt", PreviewKind::InvalidUtf8),
        ("incomplete.txt", PreviewKind::InvalidUtf8),
    ] {
        let reply = shell
            .execute(&format!("preview {path}"), &mut files)
            .unwrap();
        let Ok(Output::Preview(preview)) = reply.result else {
            panic!()
        };
        assert_eq!(preview.kind(), kind);
        assert_eq!(preview.text(), None);
        assert!(!preview.truncated);
    }
    let Ok(Output::Preview(preview)) = shell
        .execute("preview exact.txt", &mut files)
        .unwrap()
        .result
    else {
        panic!()
    };
    assert_eq!(preview.bytes(), exact);
    assert!(preview.text().unwrap().ends_with('中'));
    assert!(!preview.truncated);
    let Ok(Output::Preview(preview)) = shell
        .execute("preview split.txt", &mut files)
        .unwrap()
        .result
    else {
        panic!()
    };
    assert_eq!(preview.bytes(), &split[..65_536]);
    assert_eq!(
        preview.text(),
        Some(core::str::from_utf8(&split[..65_534]).unwrap())
    );
    assert!(preview.truncated);
    assert!(
        matches!(shell.execute("cat split.txt", &mut files).unwrap().result,
            Ok(Output::Bytes { bytes, offset: 0, eof: false }) if bytes == split[..4096]
        )
    );
    assert!(matches!(
        shell.execute("preview absent", &mut files).unwrap().result,
        Err(Error::Service(SystemError {
            code: Code::NotFound,
            ..
        }))
    ));
    assert_eq!(files.generation(), 0);
}

#[test]
fn host_equivalence_trace_preserves_success_conflict_and_detail() {
    extern crate std;
    let (mut disk, layout) = crate::services::tests::formatted();
    let mut files = FileService::new(
        crate::services::fat::FatBackend::new(&mut disk, layout),
        BootId([1; 16]),
    )
    .unwrap();
    let mut shell = Shell::new();
    // 与真实 guest 使用相同的前置服务操作顺序；预期内容在两侧另行断言。
    shell.execute("ls", &mut files).unwrap();
    shell
        .execute("write /data/../escape x", &mut files)
        .unwrap();
    let explain = format!("explain {:032x}:3", u128::from_be_bytes([1; 16]));
    for (label, command) in [
        (
            "create",
            "write \"note one.txt\" \"hello \\\"quoted\\\"\\n\"",
        ),
        ("conflict", "write \"note one.txt\" again"),
        ("cat", "cat \"note one.txt\""),
        ("explain", explain.as_str()),
    ] {
        let r = shell.execute(command, &mut files).unwrap();
        if label == "conflict" {
            assert!(matches!(
                r.result,
                Err(Error::Service(SystemError {
                    code: Code::AlreadyExists,
                    ..
                }))
            ));
        } else {
            assert!(r.result.is_ok());
        }
        let mut json = String::new();
        render::reply(&mut json, &r).unwrap();
        std::println!("RR:HOST:{label} {json}");
    }
}

#[test]
#[ignore = "由 xtask 提供 AT06 公用字节输入"]
fn at06_console_trace() {
    extern crate std;
    let path = std::env::var_os("RADISHROOT_AT06_INPUT").expect("AT06 input fixture");
    let bytes = std::fs::read(path).expect("AT06 input bytes");
    let (mut disk, layout) = crate::services::tests::formatted();
    let mut files = FileService::new(
        crate::services::fat::FatBackend::new(&mut disk, layout),
        BootId([1; 16]),
    )
    .unwrap();
    std::println!(
        "\nRR:CONSOLE:READY boot_id={:032x} line_bytes={LINE_BYTES} history={} cwd=/data",
        u128::from_be_bytes(files.boot_id().0),
        history::ENTRIES
    );
    std::println!(
        "RR:AT06:VOLUME {:032x}",
        u128::from_be_bytes(files.volume().unwrap().id.0)
    );
    let mut input = Input::new();
    let mut shell = Shell::new();
    let mut completed = 0;
    for byte in bytes {
        match input.receive(byte, shell.history()) {
            Action::Submitted(line) => {
                let reply = shell.execute_borrowed(&line, &mut files).unwrap();
                let mut json = String::new();
                render::reply(&mut json, &reply).unwrap();
                std::println!("RR:CONSOLE:REPLY {json}");
                completed += 1;
            }
            Action::Rejected(error) => {
                std::println!("RR:CONSOLE:INPUT_ERROR code={error:?} line_discarded=1");
            }
            Action::None | Action::Changed(_) | Action::Recalled => (),
        }
    }
    std::println!(
        "RR:T09:RESULT commands={completed} records={} generation={} changes={} state={:?}",
        files.operations.iter().count(),
        files.generation(),
        files.changes.iter().count(),
        files.volume().unwrap().mount_state
    );
}
