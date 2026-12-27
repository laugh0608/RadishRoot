//! 内置命令与查询复用共享服务，串口和图形终端消费同一类型结果。
mod diagnostic;
pub mod editor;
pub mod history;
pub mod input;
mod lexer;
pub mod parser;
mod preview;
pub mod query;
pub mod render;
pub mod status;
use crate::services::{self, path::Path, *};
use alloc::{string::String, vec::Vec};
use history::{History, HistoryMemory, HistoryRows};
use parser::{Command, ParseError};
pub use preview::{Preview, PreviewKind};
pub const LINE_BYTES: usize = 4096;
pub const READ_BYTES: usize = 4096;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Parse(ParseError),
    Service(SystemError),
    ServiceIdentity(Code),
    ResourceLimit { evicted_results: usize },
    QueryExecution(query::ExecutionError),
    NoNextPage,
    ForeignBoot,
    OperationUnavailable { evicted: u64 },
    OperationEvicted { evicted: u64 },
    ObjectUnavailable { kind: status::Kind, id: [u8; 16] },
}
pub enum Output<'a> {
    Synced,
    PowerPrepared(services::power::Action),
    Help,
    History(HistoryRows<'a>),
    Cleared,
    Directory(Path),
    Files(ListPage),
    Table(query::Table),
    Preview(Preview),
    Bytes {
        bytes: Vec<u8>,
        eof: bool,
        offset: u64,
    },
    Created(FileRef),
    Removed(Path),
    Renamed {
        source: Path,
        target: FileRef,
    },
    Copied {
        source: Path,
        target: FileRef,
        bytes: usize,
        overwritten: bool,
    },
    CopyQueued,
    Overwritten(FileRef),
    Operations {
        records: Vec<OperationRecord>,
        evicted: u64,
    },
    Explanation {
        record: OperationRecord,
        events: Vec<OperationEvent>,
        events_evicted: u64,
    },
}
pub struct Reply<'a> {
    pub command_id: u64,
    pub operation_id: Option<OperationId>,
    pub result: Result<Output<'a>, Error>,
}
pub struct Shell {
    history: HistoryMemory,
    cwd: Path,
    next_command: u64,
    next_page: Option<(String, ListCursor)>,
    memory_source: Option<status::MemorySource>,
}
fn operation_snapshot_limit(_: alloc::collections::TryReserveError) -> Error {
    Error::ResourceLimit { evicted_results: 0 }
}
#[cfg(not(target_os = "none"))]
impl Default for Shell {
    fn default() -> Self {
        Self::new()
    }
}
impl Shell {
    #[cfg(not(target_os = "none"))]
    pub fn new() -> Self {
        Self::with_history(History::host_memory())
    }
    pub fn history(&self) -> &History {
        self.history.as_ref().borrow()
    }
    pub fn with_history(history: HistoryMemory) -> Self {
        Self {
            history,
            cwd: Path::root(),
            next_command: 1,
            next_page: None,
            memory_source: None,
        }
    }
    pub fn with_memory_source(mut self, source: status::MemorySource) -> Self {
        self.memory_source = Some(source);
        self
    }
    pub(crate) fn open_directory(&mut self, page: ListPage) {
        self.cwd = page.directory;
        self.next_page = None;
    }
    pub(crate) fn directory(&self) -> &Path {
        &self.cwd
    }
    pub fn complete_copy(command_id: u64, reply: services::Reply) -> Reply<'static> {
        let result = reply
            .result
            .map_err(Error::Service)
            .map(|output| match output {
                services::Output::Copied {
                    source,
                    target,
                    bytes,
                    overwritten,
                } => Output::Copied {
                    source,
                    target,
                    bytes,
                    overwritten,
                },
                _ => unreachable!("completed copy result"),
            });
        Reply {
            command_id,
            operation_id: Some(reply.operation_id),
            result,
        }
    }
    pub fn execute<B: Backend>(
        &mut self,
        line: &str,
        files: &mut FileService<B>,
    ) -> Result<Reply<'static>, Code> {
        self.execute_with_history(line, files, Self::capture_history)
    }

    /// 立即消费的回复可以直接借用历史环，借用结束后才能再次提交。
    pub fn execute_borrowed<B: Backend>(
        &mut self,
        line: &str,
        files: &mut FileService<B>,
    ) -> Result<Reply<'_>, Code> {
        self.execute_with_history(line, files, |history| Ok(HistoryRows::Session(history)))
    }

    pub(crate) fn execute_with_history<'s, 'r, B: Backend>(
        &'s mut self,
        line: &str,
        files: &mut FileService<B>,
        capture: impl FnOnce(&'s History) -> Result<HistoryRows<'r>, Error>,
    ) -> Result<Reply<'r>, Code> {
        let id = self.record_submission(line)?;
        Ok(self.execute_parsed(id, parser::parse_in(line, &self.cwd), files, capture))
    }
    fn record_submission(&mut self, line: &str) -> Result<u64, Code> {
        let id = self.allocate_command_id()?;
        if line.len() <= LINE_BYTES && !line.trim().is_empty() {
            self.history.as_mut().borrow_mut().record(id, line);
        }
        Ok(id)
    }
    pub(crate) fn export_diagnostic<B: Backend>(
        &mut self,
        target: &Path,
        overwrite: bool,
        files: &mut FileService<B>,
    ) -> Result<(String, Reply<'static>), Code> {
        // FAT 路径不含双引号或反斜线。此行仅供历史和结果展示，执行时直接提交类型化请求。
        let flag = if overwrite { "--overwrite " } else { "" };
        let line = alloc::format!("diagnose export {flag}\"{}\"", target.as_str());
        let command_id = self.record_submission(&line)?;
        let command = Command::DiagnoseExport {
            path: String::from(target.as_str()),
            overwrite,
            focus: None,
        };
        let reply = self.execute_parsed(command_id, Ok(command), files, Self::capture_history);
        Ok((line, reply))
    }
    pub(crate) fn explain<B: Backend>(
        &mut self,
        id: OperationId,
        files: &mut FileService<B>,
    ) -> Result<Reply<'static>, Code> {
        let command_id = self.allocate_command_id()?;
        Ok(self.execute_parsed(
            command_id,
            Ok(Command::Explain(id)),
            files,
            Self::capture_history,
        ))
    }
    pub(crate) fn preview_file<B: Backend>(
        &mut self,
        reference: FileRef,
        files: &mut FileService<B>,
    ) -> Result<Reply<'static>, Code> {
        let command_id = self.allocate_command_id()?;
        Ok(self.execute_parsed(
            command_id,
            Ok(Command::Preview {
                path: String::from(reference.path.as_str()),
                reference: Some(reference),
            }),
            files,
            Self::capture_history,
        ))
    }
    fn capture_history(history: &History) -> Result<HistoryRows<'static>, Error> {
        history
            .snapshot()
            .map_err(|_| Error::ResourceLimit { evicted_results: 0 })
    }

    fn allocate_command_id(&mut self) -> Result<u64, Code> {
        if self.next_command == u64::MAX {
            return Err(Code::IdentityExhausted);
        }
        let command_id = self.next_command;
        self.next_command += 1;
        Ok(command_id)
    }
    fn execute_parsed<'s, 'r, B: Backend>(
        &'s mut self,
        command_id: u64,
        command: Result<Command, ParseError>,
        files: &mut FileService<B>,
        capture: impl FnOnce(&'s History) -> Result<HistoryRows<'r>, Error>,
    ) -> Reply<'r> {
        let mut operation_id = None;
        let result = (|| {
            let command = command.map_err(Error::Parse)?;
            let diagnostic_text = if let Command::DiagnoseExport { focus, .. } = &command {
                if let Some(id) = focus {
                    files.operation(*id).map_err(|error| match error {
                        OperationLookupError::ForeignBoot => Error::ForeignBoot,
                        OperationLookupError::Unavailable => Error::OperationUnavailable {
                            evicted: files.operations.evicted,
                        },
                        OperationLookupError::Evicted => Error::OperationEvicted {
                            evicted: files.operations.evicted,
                        },
                    })?;
                }
                let export_operation = files.next_operation_id().map_err(Error::ServiceIdentity)?;
                Some(
                    diagnostic::snapshot(files, self.memory_source, *focus, export_operation)
                        .map_err(|_| Error::ResourceLimit { evicted_results: 0 })?,
                )
            } else {
                None
            };
            let request = match command {
                Command::Query(plan) => {
                    return query::execute(
                        plan,
                        &self.cwd,
                        files,
                        &mut operation_id,
                        self.memory_source,
                    )
                    .map(Output::Table);
                }
                Command::Status(selection) => {
                    let plan = query::Plan::new(query::Source::Status(selection))
                        .map_err(Error::QueryExecution)?;
                    return query::execute(
                        plan,
                        &self.cwd,
                        files,
                        &mut operation_id,
                        self.memory_source,
                    )
                    .map(Output::Table);
                }
                Command::Power(action) => Request::Power(action),
                Command::History => return capture(self.history()).map(Output::History),
                Command::Clear => return Ok(Output::Cleared),
                Command::Help => return Ok(Output::Help),
                Command::PrintDirectory => return Ok(Output::Directory(self.cwd.clone())),
                Command::Operations => {
                    let retained = files.operations.iter();
                    let mut records = Vec::new();
                    records
                        .try_reserve_exact(retained.len())
                        .map_err(operation_snapshot_limit)?;
                    for record in retained {
                        records.push(record.try_clone().map_err(operation_snapshot_limit)?);
                    }
                    return Ok(Output::Operations {
                        records,
                        evicted: files.operations.evicted,
                    });
                }
                Command::Explain(id) => {
                    let evicted = files.operations.evicted;
                    let record = files
                        .operation(id)
                        .map_err(|error| match error {
                            OperationLookupError::ForeignBoot => Error::ForeignBoot,
                            OperationLookupError::Unavailable => {
                                Error::OperationUnavailable { evicted }
                            }
                            OperationLookupError::Evicted => Error::OperationEvicted { evicted },
                        })?
                        .try_clone()
                        .map_err(operation_snapshot_limit)?;
                    let mut events = Vec::new();
                    let matching = || {
                        files
                            .events
                            .iter()
                            .filter(|e| e.operation_id == id)
                            .copied()
                    };
                    events
                        .try_reserve_exact(matching().count())
                        .map_err(operation_snapshot_limit)?;
                    events.extend(matching());
                    return Ok(Output::Explanation {
                        record,
                        events,
                        events_evicted: files.events.evicted,
                    });
                }
                Command::DiagnoseExport {
                    ref path,
                    overwrite,
                    ..
                } => {
                    let text = diagnostic_text.as_deref().expect("diagnostic text");
                    if overwrite {
                        Request::OverwriteText { path, text }
                    } else {
                        Request::CreateText { path, text }
                    }
                }
                Command::List(ref path) => {
                    if files.active_copy().is_none() {
                        self.next_page = None;
                    }
                    Request::List { path, cursor: None }
                }
                Command::ChangeDirectory(ref path) => Request::List { path, cursor: None },
                Command::Next => {
                    let (path, cursor) = self.next_page.as_ref().ok_or(Error::NoNextPage)?;
                    Request::List {
                        path,
                        cursor: Some(cursor),
                    }
                }
                Command::Write { ref path, ref text } => Request::CreateText { path, text },
                Command::OverwriteText { ref path, ref text } => {
                    Request::OverwriteText { path, text }
                }
                Command::MakeDirectory(ref path) => Request::CreateDirectory { path },
                Command::Remove(ref path) => Request::Remove {
                    path,
                    reference: None,
                },
                Command::Rename {
                    ref source,
                    ref destination,
                } => Request::Rename {
                    source,
                    destination,
                    reference: None,
                },
                Command::Copy {
                    ref source,
                    ref destination,
                    overwrite,
                } => Request::Copy {
                    source,
                    destination,
                    reference: None,
                    overwrite: if overwrite {
                        Overwrite::Explicit
                    } else {
                        Overwrite::Deny
                    },
                },
                Command::Cat { ref path, offset } => Request::Read {
                    path,
                    offset,
                    limit: READ_BYTES,
                    reference: None,
                },
                Command::Preview {
                    ref path,
                    ref reference,
                } => Request::Read {
                    path,
                    offset: 0,
                    limit: services::MAX_BYTES,
                    reference: reference.as_ref(),
                },
            };
            let r = files
                .execute(&self.cwd, request)
                .map_err(Error::ServiceIdentity)?;
            operation_id = Some(r.operation_id);
            let result = r.result.map_err(Error::Service)?;
            Ok(match result {
                services::Output::Synced => Output::Synced,
                services::Output::PowerPrepared(a) => Output::PowerPrepared(a),
                services::Output::List(page) if matches!(command, Command::ChangeDirectory(_)) => {
                    self.open_directory(page);
                    Output::Directory(self.cwd.clone())
                }
                services::Output::List(page) => {
                    self.next_page = page
                        .next
                        .as_ref()
                        .map(|c| (String::from(c.directory.path.as_str()), c.clone()));
                    Output::Files(page)
                }
                services::Output::Read { bytes, eof } => match command {
                    Command::Cat { offset, .. } => Output::Bytes { bytes, eof, offset },
                    Command::Preview { .. } => Output::Preview(Preview::new(bytes, eof)),
                    _ => unreachable!("read reply requires a read command"),
                },
                services::Output::Created(reference) => Output::Created(reference),
                services::Output::Removed(path) => Output::Removed(path),
                services::Output::Renamed { source, target } => Output::Renamed { source, target },
                services::Output::Copied {
                    source,
                    target,
                    bytes,
                    overwritten,
                } => Output::Copied {
                    source,
                    target,
                    bytes,
                    overwritten,
                },
                services::Output::CopyQueued => Output::CopyQueued,
                services::Output::Overwritten(reference) => Output::Overwritten(reference),
                services::Output::File(_) => unreachable!("lookup is a file pane request"),
                services::Output::LocatePage { .. } => {
                    unreachable!("locate is a workbench request")
                }
            })
        })();
        Reply {
            command_id,
            operation_id,
            result,
        }
    }
}
#[cfg(test)]
mod tests;
