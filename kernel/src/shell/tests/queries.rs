use super::*;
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
    // 正常入口已通过完整预检，但当前批次尚无执行器。
    for line in ["ls | sort size_bytes", "help | select name"] {
        let reply = shell.execute(line, &mut files).unwrap();
        assert!(matches!(
            reply.result,
            Err(Error::QueryExecutionUnavailable)
        ));
        assert!(reply.operation_id.is_none());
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
