use super::{
    LINE_BYTES, lexer,
    query::{self, Plan, QueryError, SourceKind},
};
use crate::services::{BootId, FileRef, OperationId, path::Path};
use alloc::{string::String, vec::Vec};
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    Length,
    Arguments,
    Quote,
    Escape,
    Control,
    Operator,
    UnknownCommand,
    Number,
    Identity,
    Query(QueryError),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Query(Plan),
    Power(crate::services::power::Action),
    Help,
    History,
    Clear,
    ChangeDirectory(String),
    PrintDirectory,
    List(String),
    Next,
    Write {
        path: String,
        text: String,
    },
    OverwriteText {
        path: String,
        text: String,
    },
    MakeDirectory(String),
    Remove(String),
    Rename {
        source: String,
        destination: String,
    },
    Copy {
        source: String,
        destination: String,
        overwrite: bool,
    },
    Cat {
        path: String,
        offset: u64,
    },
    Preview {
        path: String,
        reference: Option<FileRef>,
    },
    Operations,
    Explain(OperationId),
}
pub struct CommandSpec {
    pub name: &'static str,
    pub usage: &'static str,
    pub modifies: bool,
    pub result: &'static str,
    pub query_source: Option<SourceKind>,
}
pub const COMMANDS: [CommandSpec; 18] = [
    CommandSpec {
        name: "sync",
        usage: "sync",
        query_source: None,
        modifies: true,
        result: "synced",
    },
    CommandSpec {
        name: "reboot",
        usage: "reboot",
        query_source: None,
        modifies: true,
        result: "power-prepared",
    },
    CommandSpec {
        name: "shutdown",
        usage: "shutdown",
        query_source: None,
        modifies: true,
        result: "power-prepared",
    },
    CommandSpec {
        name: "help",
        usage: "help",
        query_source: Some(SourceKind::Help),
        modifies: false,
        result: "help",
    },
    CommandSpec {
        name: "history",
        usage: "history",
        query_source: None,
        modifies: false,
        result: "history",
    },
    CommandSpec {
        name: "clear",
        usage: "clear",
        query_source: None,
        modifies: false,
        result: "cleared",
    },
    CommandSpec {
        name: "cd",
        usage: "cd <path>",
        query_source: None,
        modifies: false,
        result: "directory",
    },
    CommandSpec {
        name: "pwd",
        usage: "pwd",
        query_source: None,
        modifies: false,
        result: "directory",
    },
    CommandSpec {
        name: "ls",
        usage: "ls [path] | ls --next",
        query_source: Some(SourceKind::Files),
        modifies: false,
        result: "files",
    },
    CommandSpec {
        name: "write",
        usage: "write [--overwrite] <path> <text> (overwrite requires an existing file)",
        query_source: None,
        modifies: true,
        result: "created | overwritten",
    },
    CommandSpec {
        name: "mkdir",
        usage: "mkdir <path> (parent must exist)",
        query_source: None,
        modifies: true,
        result: "created",
    },
    CommandSpec {
        name: "rm",
        usage: "rm <path> (file or empty directory, no trash)",
        query_source: None,
        modifies: true,
        result: "removed",
    },
    CommandSpec {
        name: "mv",
        usage: "mv <source> <destination> (file on same volume, no overwrite)",
        query_source: None,
        modifies: true,
        result: "renamed",
    },
    CommandSpec {
        name: "cp",
        usage: "cp [--overwrite] <source> <destination> (single file, same volume)",
        query_source: None,
        modifies: true,
        result: "copied",
    },
    CommandSpec {
        name: "cat",
        usage: "cat <path> [offset] (up to 4096 bytes)",
        query_source: None,
        modifies: false,
        result: "bytes",
    },
    CommandSpec {
        name: "preview",
        usage: "preview <path> (first 64 KiB)",
        query_source: None,
        modifies: false,
        result: "preview",
    },
    CommandSpec {
        name: "operations",
        usage: "operations",
        query_source: None,
        modifies: false,
        result: "operations",
    },
    CommandSpec {
        name: "explain",
        usage: "explain <boot-hex:sequence>",
        query_source: None,
        modifies: false,
        result: "explanation",
    },
];
fn number(text: &str) -> Result<u64, ParseError> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ParseError::Number);
    }
    text.parse().map_err(|_| ParseError::Number)
}
fn identity(text: &str) -> Result<OperationId, ParseError> {
    let (boot, sequence) = text.split_once(':').ok_or(ParseError::Identity)?;
    if boot.len() != 32 || !boot.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ParseError::Identity);
    }
    let id = u128::from_str_radix(boot, 16).map_err(|_| ParseError::Identity)?;
    let sequence = number(sequence)?;
    if id == 0 || sequence == 0 {
        return Err(ParseError::Identity);
    }
    Ok(OperationId {
        boot: BootId(id.to_be_bytes()),
        sequence,
    })
}
pub fn parse(line: &str) -> Result<Command, ParseError> {
    parse_in(line, &Path::root())
}

pub(super) fn parse_in(line: &str, cwd: &Path) -> Result<Command, ParseError> {
    if line.len() > LINE_BYTES {
        return Err(ParseError::Length);
    }
    let mut chars = line.chars();
    let first = lexer::segment(&mut chars);
    if first.more
        || first
            .words
            .first()
            .is_some_and(|w| query::is_transform(&w.text))
    {
        return query::compile(first, &mut chars, cwd)
            .map(Command::Query)
            .map_err(ParseError::Query);
    }
    if let Some((error, _)) = first.error {
        return Err(match error {
            lexer::LexError::Arguments => ParseError::Arguments,
            lexer::LexError::Quote => ParseError::Quote,
            lexer::LexError::Escape => ParseError::Escape,
            lexer::LexError::Control => ParseError::Control,
            lexer::LexError::Operator => ParseError::Operator,
        });
    }
    if first.words.iter().any(|w| w.angle) {
        return Err(ParseError::Operator);
    }
    let args: Vec<_> = first.words.iter().map(|w| w.text.as_str()).collect();
    Ok(match args.as_slice() {
        [] => return Err(ParseError::Empty),
        ["sync"] => Command::Power(crate::services::power::Action::Sync),
        ["reboot"] => Command::Power(crate::services::power::Action::Reboot),
        ["shutdown"] => Command::Power(crate::services::power::Action::Shutdown),
        ["help"] => Command::Help,
        ["history"] => Command::History,
        ["clear"] => Command::Clear,
        ["cd", path] => Command::ChangeDirectory(String::from(*path)),
        ["pwd"] => Command::PrintDirectory,
        ["ls"] => Command::List(String::from(".")),
        ["ls", "--next"] => Command::Next,
        ["ls", path] => Command::List(String::from(*path)),
        ["write", "--overwrite", path, text] => Command::OverwriteText {
            path: String::from(*path),
            text: String::from(*text),
        },
        ["write", path, text] if *path != "--overwrite" => Command::Write {
            path: String::from(*path),
            text: String::from(*text),
        },
        ["mkdir", path] => Command::MakeDirectory(String::from(*path)),
        ["rm", path] => Command::Remove(String::from(*path)),
        ["mv", source, destination] => Command::Rename {
            source: String::from(*source),
            destination: String::from(*destination),
        },
        ["cp", "--overwrite", source, destination] => Command::Copy {
            source: String::from(*source),
            destination: String::from(*destination),
            overwrite: true,
        },
        ["cp", source, destination] if *source != "--overwrite" => Command::Copy {
            source: String::from(*source),
            destination: String::from(*destination),
            overwrite: false,
        },
        ["cat", path] => Command::Cat {
            path: String::from(*path),
            offset: 0,
        },
        ["cat", path, offset] => Command::Cat {
            path: String::from(*path),
            offset: number(offset)?,
        },
        ["preview", path] => Command::Preview {
            path: String::from(*path),
            reference: None,
        },
        ["operations"] => Command::Operations,
        ["explain", id] => Command::Explain(identity(id)?),
        [name, ..] if COMMANDS.iter().any(|s| s.name == *name) => {
            return Err(ParseError::Arguments);
        }
        _ => return Err(ParseError::UnknownCommand),
    })
}
