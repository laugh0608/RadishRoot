use super::LINE_BYTES;
use crate::services::{BootId, FileRef, OperationId};
use alloc::{string::String, vec::Vec};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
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
}
pub const COMMANDS: [CommandSpec; 18] = [
    CommandSpec {
        name: "sync",
        usage: "sync",
        modifies: true,
        result: "synced",
    },
    CommandSpec {
        name: "reboot",
        usage: "reboot",
        modifies: true,
        result: "power-prepared",
    },
    CommandSpec {
        name: "shutdown",
        usage: "shutdown",
        modifies: true,
        result: "power-prepared",
    },
    CommandSpec {
        name: "help",
        usage: "help",
        modifies: false,
        result: "help",
    },
    CommandSpec {
        name: "history",
        usage: "history",
        modifies: false,
        result: "history",
    },
    CommandSpec {
        name: "clear",
        usage: "clear",
        modifies: false,
        result: "cleared",
    },
    CommandSpec {
        name: "cd",
        usage: "cd <path>",
        modifies: false,
        result: "directory",
    },
    CommandSpec {
        name: "pwd",
        usage: "pwd",
        modifies: false,
        result: "directory",
    },
    CommandSpec {
        name: "ls",
        usage: "ls [path] | ls --next",
        modifies: false,
        result: "files",
    },
    CommandSpec {
        name: "write",
        usage: "write [--overwrite] <path> <text> (overwrite requires an existing file)",
        modifies: true,
        result: "created | overwritten",
    },
    CommandSpec {
        name: "mkdir",
        usage: "mkdir <path> (parent must exist)",
        modifies: true,
        result: "created",
    },
    CommandSpec {
        name: "rm",
        usage: "rm <path> (file or empty directory, no trash)",
        modifies: true,
        result: "removed",
    },
    CommandSpec {
        name: "mv",
        usage: "mv <source> <destination> (file on same volume, no overwrite)",
        modifies: true,
        result: "renamed",
    },
    CommandSpec {
        name: "cp",
        usage: "cp [--overwrite] <source> <destination> (single file, same volume)",
        modifies: true,
        result: "copied",
    },
    CommandSpec {
        name: "cat",
        usage: "cat <path> [offset] (up to 4096 bytes)",
        modifies: false,
        result: "bytes",
    },
    CommandSpec {
        name: "preview",
        usage: "preview <path> (first 64 KiB)",
        modifies: false,
        result: "preview",
    },
    CommandSpec {
        name: "operations",
        usage: "operations",
        modifies: false,
        result: "operations",
    },
    CommandSpec {
        name: "explain",
        usage: "explain <boot-hex:sequence>",
        modifies: false,
        result: "explanation",
    },
];
fn words(line: &str) -> Result<Vec<String>, ParseError> {
    if line.len() > LINE_BYTES {
        return Err(ParseError::Length);
    }
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut started = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c.is_control() && c != '\t' {
            return Err(ParseError::Control);
        }
        if c == '\\' && quote != Some('\'') {
            let escaped = match chars.next().ok_or(ParseError::Escape)? {
                '\\' => '\\',
                '"' => '"',
                '\'' => '\'',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                _ => return Err(ParseError::Escape),
            };
            word.push(escaped);
            started = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None
            } else {
                word.push(c)
            };
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            started = true;
            continue;
        }
        if c == ' ' || c == '\t' {
            if started {
                words.push(core::mem::take(&mut word));
                started = false;
                if words.len() > 8 {
                    return Err(ParseError::Arguments);
                }
            }
        } else {
            if matches!(c, '|' | ';' | '&' | '<' | '>' | '$' | '`') {
                return Err(ParseError::Operator);
            }
            word.push(c);
            started = true
        }
    }
    if quote.is_some() {
        return Err(ParseError::Quote);
    }
    if started {
        words.push(word)
    }
    if words.len() > 8 {
        return Err(ParseError::Arguments);
    }
    if words.is_empty() {
        return Err(ParseError::Empty);
    }
    Ok(words)
}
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
    let w = words(line)?;
    let a: Vec<&str> = w.iter().map(String::as_str).collect();
    Ok(match a.as_slice() {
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
