use super::*;
use crate::services::tests::QueryDirectory;
use query::{
    Comparison::*, Direction::*, Field::*, Literal, QueryCode, QueryError, Source, Transform::*,
};

#[test]
fn binds_sources_literals_and_projection_against_the_previous_schema() {
    let cwd = crate::services::path::Path::root().resolve("work").unwrap();
    let Command::Query(plan) = parser::parse_in(
        r#"ls "../archive" | where kind == "file"|sort size_bytes desc|select size_bytes , name|where size_bytes >= 10|select name"#,
        &cwd,
    ).unwrap() else { panic!("query plan") };
    assert_eq!(
        plan.source,
        Source::Files(
            crate::services::path::Path::root()
                .resolve("archive")
                .unwrap()
        )
    );
    assert_eq!(plan.columns, [Name]);
    assert_eq!(
        plan.stages,
        [
            Where(Kind, Equal, Literal::Text("file".into())),
            Sort(SizeBytes, Descending),
            Select(vec![SizeBytes, Name]),
            Where(SizeBytes, GreaterEqual, Literal::Integer(10)),
            Select(vec![Name]),
        ]
    );
    let Command::Query(plan) =
        parse("help|where modifies == true|select modifies,name|sort name").unwrap()
    else {
        panic!("help plan")
    };
    assert_eq!(plan.source, Source::Help);
    assert_eq!(
        plan.stages,
        [
            Where(Modifies, Equal, Literal::Boolean(true)),
            Select(vec![Modifies, Name]),
            Sort(Name, Ascending)
        ]
    );
    assert_eq!(plan.columns, [Modifies, Name]);
    assert_eq!(plan.columns[0].scalar_type(), query::ScalarType::Bool);
    assert!(!Modifies.nullable() && SizeBytes.nullable());
}

#[test]
fn distinguishes_quoted_literals_pipes_and_bare_comparisons() {
    for (line, expected) in [
        (
            r#"help|where name == 'a|b'"#,
            Where(Name, Equal, Literal::Text("a|b".into())),
        ),
        (
            r#"help|where usage == "a\"|界\n""#,
            Where(Usage, Equal, Literal::Text("a\"|界\n".into())),
        ),
        (
            "ls|where name == 'null'",
            Where(Name, Equal, Literal::Text("null".into())),
        ),
        (
            "ls|where name != null",
            Where(Name, NotEqual, Literal::Null),
        ),
        (
            "ls|where name <= ''",
            Where(Name, LessEqual, Literal::Text(String::new())),
        ),
        (
            "ls|where size_bytes < 18446744073709551615",
            Where(SizeBytes, Less, Literal::Integer(u64::MAX)),
        ),
        (
            "ls|where size_bytes > 00",
            Where(SizeBytes, Greater, Literal::Integer(0)),
        ),
        (
            "help|where modifies != false",
            Where(Modifies, NotEqual, Literal::Boolean(false)),
        ),
    ] {
        let Command::Query(plan) = parse(line).unwrap() else {
            panic!("plan for {line}")
        };
        assert_eq!(plan.stages, [expected], "{line}");
    }
    assert_eq!(
        parse(r#"write file 'a|b<c;d'"#),
        Ok(Command::Write {
            path: "file".into(),
            text: "a|b<c;d".into()
        })
    );
    let base = "help | where name == '";
    let full = format!("{base}{}'", "x".repeat(LINE_BYTES - base.len() - 1));
    assert!(matches!(parse(&full), Ok(Command::Query(_))));
    assert_eq!(parse(&(full + " ")), Err(ParseError::Length));
}

#[test]
fn invalid_stages_never_reach_the_service_or_change_the_session_cursor() {
    use QueryCode::*;
    use alloc::rc::Rc;
    use core::cell::Cell;
    let calls = Rc::new(Cell::new(0));
    let mut files = service_with_calls(false, false, calls.clone());
    let mut shell = Shell::new();
    for i in 0..201 {
        shell
            .execute(&format!("write f{i:03} x"), &mut files)
            .unwrap()
            .result
            .unwrap();
    }
    let Command::List(_) = parse("ls").unwrap() else {
        panic!("ordinary list")
    };
    assert!(
        matches!(shell.execute("ls", &mut files).unwrap().result, Ok(Output::Files(p)) if p.next.is_some())
    );
    let before = (
        calls.get(),
        files.generation(),
        files.operations.iter().last().unwrap().id,
    );
    for (line, stage, code, token) in [
        ("write x y | select name", 1, UnsupportedSource, "write"),
        ("shutdown | sort name", 1, UnsupportedSource, "shutdown"),
        ("cd elsewhere | sort name", 1, UnsupportedSource, "cd"),
        ("clear | select name", 1, UnsupportedSource, "clear"),
        ("ls --next|sort name", 1, UnsupportedSource, "--next"),
        ("ls nowhere extra|sort name", 1, Arguments, "ls"),
        ("ls | rm x", 2, UnsupportedTransform, "rm"),
        ("ls | sort name | reboot", 3, UnsupportedTransform, "reboot"),
        (
            "ls | select name | sort size_bytes",
            3,
            UnknownField,
            "size_bytes",
        ),
        ("ls | select name | select path", 3, UnknownField, "path"),
        ("help | where name == 10", 2, TypeMismatch, "name"),
        (
            "ls | where size_bytes == \"10\"",
            2,
            TypeMismatch,
            "size_bytes",
        ),
        ("help | where modifies > true", 2, InvalidComparison, ">"),
        ("ls | where size_bytes <= null", 2, InvalidComparison, "<="),
        (
            "ls | where size_bytes == 18446744073709551616",
            2,
            InvalidLiteral,
            "18446744073709551616",
        ),
        ("help | where name == bare", 2, InvalidLiteral, "bare"),
        ("ls | select name,name", 2, DuplicateField, "name"),
        ("ls | select name,,path", 2, Arguments, ","),
        ("ls | select name,", 2, Arguments, ","),
        ("ls | select name path", 2, Arguments, "path"),
        ("ls | select 'name,path'", 2, UnknownField, "name,path"),
        ("ls | sort name down", 2, InvalidDirection, "down"),
        ("sort name", 1, UnsupportedSource, "sort"),
        ("| select name", 1, EmptyStage, ""),
        ("ls || sort name", 2, EmptyStage, ""),
        ("ls | select name |", 3, EmptyStage, ""),
        (
            "ls | sort >name",
            2,
            Syntax(lexer::LexError::Operator),
            ">name",
        ),
        (
            "help | where name == 'unclosed",
            2,
            Syntax(lexer::LexError::Quote),
            "'",
        ),
        (
            r#"ls | where name == "\q""#,
            2,
            Syntax(lexer::LexError::Escape),
            r#"\q"#,
        ),
        (
            "ls ../../escape | sort name",
            1,
            InvalidPath(crate::services::path::PathError::OutsideVolume),
            "../../escape",
        ),
    ] {
        let reply = shell.execute(line, &mut files).unwrap();
        let expected = QueryError {
            stage,
            code,
            token: token.into(),
        };
        assert!(
            matches!(reply.result, Err(Error::Parse(ParseError::Query(ref e))) if e == &expected),
            "{line}"
        );
        assert!(reply.operation_id.is_none(), "{line}");
        assert_eq!(
            shell.history().get(shell.history().len() - 1),
            Some((reply.command_id, line))
        );
    }
    let reply = shell
        .execute(
            "help | where modifies == true | select name,modifies",
            &mut files,
        )
        .unwrap();
    assert!(reply.operation_id.is_none());
    let Ok(Output::Table(table)) = reply.result else {
        panic!("help query result")
    };
    assert_eq!(table.columns(), [Name, Modifies]);
    let names = [
        "sync", "reboot", "shutdown", "write", "mkdir", "rm", "mv", "cp", "diagnose",
    ];
    assert_eq!(table.rows().len(), names.len());
    for (row, name) in table.rows().zip(names) {
        assert_eq!(
            row,
            [query::Value::Text(name.into()), query::Value::Boolean(true)]
        );
    }
    assert_eq!(
        (
            calls.get(),
            files.generation(),
            files.operations.iter().last().unwrap().id
        ),
        before
    );
    assert_eq!(shell.directory().as_str(), "/data");
    let next = shell.execute("ls --next", &mut files).unwrap();
    assert!(
        matches!(next.result, Ok(Output::Files(p)) if p.next.is_none() && p.entries.len()==1 && p.entries[0].name=="f200")
    );
    assert_eq!(next.operation_id.unwrap().sequence, before.2.sequence + 1);
    assert_eq!(calls.get(), before.0 + 1);
}

fn file(name: String, size: u64) -> RawEntry {
    RawEntry {
        name,
        kind: FileKind::File,
        size_bytes: Some(size),
    }
}

fn directory(
    entries: Vec<RawEntry>,
    fail_at: Option<(&'static str, u32)>,
) -> FileService<QueryDirectory> {
    FileService::new(QueryDirectory { entries, fail_at }, BootId([1; 16])).unwrap()
}

fn wire(reply: &Reply) -> String {
    let mut json = String::new();
    render::reply(&mut json, reply).unwrap();
    json
}

#[test]
fn directory_order_and_failed_page_preserve_the_other_list_cursor() {
    for fail_at in [None, Some(("/data/archive", 200))] {
        let entries = (0..200)
            .map(|i| file(format!("p{i:03}.txt"), 12))
            .chain([file("kept.txt".into(), 16)])
            .collect();
        let mut files = directory(entries, fail_at);
        let mut shell = Shell::new();
        shell
            .execute("cd work", &mut files)
            .unwrap()
            .result
            .unwrap();
        let first = shell.execute("ls", &mut files).unwrap();
        assert!(
            matches!(first.result, Ok(Output::Files(p)) if p.entries.len() == 200 && p.next.is_some())
        );
        let reply = shell
            .execute(
                "ls ../archive | sort size_bytes desc | select name",
                &mut files,
            )
            .unwrap();
        let id = reply.operation_id.unwrap();
        assert_eq!(id.sequence, first.operation_id.unwrap().sequence + 2);
        assert_eq!(files.operations.iter().last().unwrap().id, id);
        if fail_at.is_some() {
            let json = wire(&reply);
            assert!(!json.contains("\"output\""));
            assert!(json.contains(r#""code":"NotFound","stage":"List","object":"/data/archive""#));
            assert!(matches!(
                reply.result,
                Err(Error::Service(SystemError {
                    code: Code::NotFound,
                    stage: Stage::List,
                    ..
                }))
            ));
        } else {
            let Ok(Output::Table(table)) = reply.result else {
                panic!("directory query result")
            };
            assert_eq!(table.columns(), [Name]);
            assert_eq!(table.rows().len(), 201);
            let expected = [String::from("kept.txt")]
                .into_iter()
                .chain((0..200).map(|i| format!("p{i:03}.txt")));
            for (row, name) in table.rows().zip(expected) {
                assert!(matches!(row, [query::Value::Text(value)] if *value == name));
            }
        }
        assert_eq!(shell.directory().as_str(), "/data/work");
        let next = shell.execute("ls --next", &mut files).unwrap();
        assert_eq!(next.operation_id.unwrap().sequence, id.sequence + 1);
        assert!(
            matches!(next.result, Ok(Output::Files(p)) if p.directory.as_str() == "/data/work"
            && p.next.is_none() && p.entries.len() == 1 && p.entries[0].name == "kept.txt")
        );
        assert_eq!(files.generation(), 0);
    }
}

#[test]
fn actual_fat_archive_query_reads_the_201st_file() {
    use crate::services::{fat::FatBackend, tests::with_directories};

    let (mut disk, layout) = with_directories(&["archive"]);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    for command in (0..200)
        .map(|i| format!("write archive/p{i:03}.txt 0123456789ab"))
        .chain([String::from("write archive/kept.txt 0123456789abcdef")])
    {
        shell.execute(&command, &mut files).unwrap().result.unwrap();
    }
    let reply = shell
        .execute(
            "ls archive | sort size_bytes desc | select name,size_bytes",
            &mut files,
        )
        .unwrap();
    assert_eq!(reply.operation_id.unwrap().sequence, 203);
    assert_eq!(files.generation(), 201);
    let Ok(Output::Table(table)) = reply.result else {
        panic!("FAT archive query")
    };
    assert_eq!(table.rows().len(), 201);
    assert_eq!(
        table.rows().next().unwrap(),
        [
            query::Value::Text("kept.txt".into()),
            query::Value::Integer(16)
        ]
    );
    for (i, row) in table.rows().skip(1).enumerate() {
        assert_eq!(
            row,
            [
                query::Value::Text(format!("p{i:03}.txt").into()),
                query::Value::Integer(12)
            ]
        );
    }
}

#[test]
fn null_numeric_order_and_multi_stage_sort_survive_projection() {
    let dir = |name: &str| RawEntry {
        name: name.into(),
        kind: FileKind::Directory,
        size_bytes: None,
    };
    let mut files = directory(
        vec![
            dir("docs"),
            file("ten".into(), 10),
            file("b".into(), 2),
            file("a".into(), 2),
            file("empty".into(), 0),
            dir("more"),
        ],
        None,
    );
    let mut shell = Shell::new();
    for (pipeline, expected) in [
        (
            "sort size_bytes | select name",
            &["empty", "b", "a", "ten", "docs", "more"][..],
        ),
        (
            "sort size_bytes desc | select name",
            &["ten", "b", "a", "empty", "docs", "more"][..],
        ),
        (
            "sort name | sort size_bytes desc | sort size_bytes | select name",
            &["empty", "a", "b", "ten", "docs", "more"][..],
        ),
        (
            "sort name | select size_bytes,name | where size_bytes >= 2 | select name",
            &["a", "b", "ten"][..],
        ),
        (
            "where size_bytes >= 2 | select name",
            &["ten", "b", "a"][..],
        ),
        (
            "where size_bytes == null | select name",
            &["docs", "more"][..],
        ),
        (
            "where size_bytes != null | select name",
            &["ten", "b", "a", "empty"][..],
        ),
        ("where size_bytes < 0 | select name", &[][..]),
    ] {
        let reply = shell
            .execute(&format!("ls | {pipeline}"), &mut files)
            .unwrap();
        let Ok(Output::Table(table)) = reply.result else {
            panic!("typed query: {pipeline}")
        };
        assert_eq!(table.columns(), [Name]);
        assert_eq!(table.rows().len(), expected.len(), "{pipeline}");
        for (row, name) in table.rows().zip(expected) {
            assert!(
                matches!(row, [query::Value::Text(value)] if value.as_ref() == *name),
                "{pipeline}"
            );
        }
    }
    let reply = shell
        .execute(
            "ls | where name <= 'b' | select size_bytes,kind,name",
            &mut files,
        )
        .unwrap();
    assert!(wire(&reply).ends_with(r#""schema":[{"name":"size_bytes","type":"u64","nullable":true},{"name":"kind","type":"string","nullable":false},{"name":"name","type":"string","nullable":false}],"records":[[2,"file","b"],[2,"file","a"]],"truncated":false}}"#));
}

#[test]
fn query_counts_retained_rows_including_empty_and_exact_page_results() {
    for count in [0usize, 200, 1000, 1001] {
        let entries = (0..count)
            .map(|i| file(format!("f{i:04}"), i as u64))
            .collect();
        let mut files = directory(entries, None);
        let mut shell = Shell::new();
        let reply = shell.execute("ls | select size_bytes", &mut files).unwrap();
        let id = reply.operation_id.unwrap();
        assert_eq!(id.sequence, count.div_ceil(200).max(1) as u64);
        if count <= 1000 {
            let Ok(Output::Table(table)) = reply.result else {
                panic!("complete {count}-row table")
            };
            assert_eq!(table.columns(), [SizeBytes]);
            assert_eq!(table.rows().len(), count);
            for (i, row) in table.rows().enumerate() {
                assert_eq!(row, [query::Value::Integer(i as u64)]);
            }
        } else {
            assert!(wire(&reply).ends_with(r#""error":{"kind":"query","stage":2,"code":"RowLimit","limit":1000,"observed":1001}}"#));
            let reply = shell
                .execute(
                    "ls | where size_bytes == 1000 | select size_bytes",
                    &mut files,
                )
                .unwrap();
            assert_eq!(reply.operation_id.unwrap().sequence, id.sequence + 6);
            assert!(wire(&reply).ends_with(r#""records":[[1000]],"truncated":false}}"#));
        }
    }
}

#[test]
fn query_counts_exact_compact_json_bytes_after_projection() {
    let part = "d".repeat(197);
    let path = format!("/data/{part}/{part}/{part}/{part}d");
    assert_eq!(path.len() + 1, 799);
    let wide_query = format!("ls {path} | select name,path,size_bytes");
    for last in [9, 10] {
        let entries = (0..999)
            .map(|i| {
                let suffix = "x".repeat(116 + usize::from(i < 312));
                file(format!("f{i:03}{suffix}"), if i == 998 { last } else { 9 })
            })
            .collect();
        let mut files = directory(entries, None);
        let mut shell = Shell::new();
        let reply = shell.execute(&wide_query, &mut files).unwrap();
        assert_eq!(reply.operation_id.unwrap().sequence, 5);
        let json = wire(&reply);
        if last == 9 {
            let records = json
                .split_once("\"records\":")
                .unwrap()
                .1
                .strip_suffix(",\"truncated\":false}}")
                .unwrap();
            assert_eq!(records.len(), 1_048_576);
            // 独立构造预期行，验证原始名称、绝对路径、列顺序和数值。
            let name = format!("f000{}", "x".repeat(117));
            assert!(records.starts_with(&format!(r#"[["{name}","{path}/{name}",9],"#)));
        } else {
            assert!(json.ends_with(r#""error":{"kind":"query","stage":2,"code":"ByteLimit","limit":1048576,"observed":1048577}}"#));
        }
        let reply = shell
            .execute(
                &format!("ls {path} | sort path | select size_bytes"),
                &mut files,
            )
            .unwrap();
        let Ok(Output::Table(table)) = reply.result else {
            panic!("projected long paths")
        };
        assert_eq!(table.rows().len(), 999);
        assert_eq!(table.rows().last().unwrap(), [query::Value::Integer(last)]);
    }
    let mut files = directory(vec![file("é".into(), 0)], None);
    let mut shell = Shell::new();
    let reply = shell
        .execute("ls | where name == 'é' | select name", &mut files)
        .unwrap();
    let json = wire(&reply);
    let records = json
        .split_once("\"records\":")
        .unwrap()
        .1
        .strip_suffix(",\"truncated\":false}}")
        .unwrap();
    assert_eq!(records, r#"[["é"]]"#);
    assert_eq!(records.len(), 8);
}
