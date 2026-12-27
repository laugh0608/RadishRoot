//! 图形终端的结果队列，按实际容器和负载容量计量。
use super::*;
use alloc::collections::TryReserveError;
use shell::history::{History, HistoryRows};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Submission {
    Terminal(String),
    DiagnosticExport { path: Path, overwrite: bool },
}

impl View {
    pub(super) fn execute_command<B: Backend, R>(
        &mut self,
        submission: Submission,
        files: &mut FileService<B>,
        capture: impl FnOnce(&History) -> Result<HistoryRows<'static>, TryReserveError>,
        report: impl FnOnce(&shell::Reply) -> R,
    ) -> Option<R> {
        let previous_count = self.results.len();
        let result = match submission {
            Submission::Terminal(line) => {
                let results = &mut self.results;
                let evicted = &mut self.evicted;
                self.shell
                    .execute_with_history(&line, files, |history| {
                        make_room(results, evicted, line.capacity() + history.snapshot_bytes())?;
                        capture(history)
                            .map_err(|_| shell::Error::ResourceLimit { evicted_results: 0 })
                    })
                    .map(|reply| (line, reply))
            }
            Submission::DiagnosticExport { path, overwrite } => {
                let result = self.shell.export_diagnostic(&path, overwrite, files);
                if !overwrite
                    && let Ok((_, reply)) = &result
                    && let Err(shell::Error::Service(error)) = &reply.result
                    && error.code == Code::AlreadyExists
                    && error.stage == Stage::Create
                    && error.object.as_ref() == Some(&path)
                {
                    self.show_dialog(FileDialog::DiagnosticOverwrite { path });
                }
                result
            }
        };
        let Ok((line, reply)) = result else {
            self.notice = Notice::IdentityExhausted;
            return None;
        };
        if matches!(reply.result, Ok(shell::Output::CopyQueued)) {
            self.copy_origin = Some((
                reply.operation_id.expect("queued copy identity"),
                CopyOrigin::Command {
                    line,
                    command_id: reply.command_id,
                },
            ));
            return None;
        }
        Some(self.store_command(line, reply, previous_count, report))
    }

    pub(super) fn store_command<R>(
        &mut self,
        line: String,
        mut reply: shell::Reply<'static>,
        previous_count: usize,
        report: impl FnOnce(&shell::Reply) -> R,
    ) -> R {
        let results = &mut self.results;
        let evicted = &mut self.evicted;
        if matches!(reply.result, Ok(shell::Output::Cleared)) {
            results.clear();
            self.selected = 0;
            self.output_scroll = 0;
            if self.details_from == DetailsFrom::Terminal {
                self.dismiss_details();
                self.detail_scroll = 0;
            }
            self.focus = Focus::Input;
            return report(&reply);
        }
        if let Err(error) = make_room(results, evicted, line.capacity() + reply_bytes(&reply)) {
            reply.result = Err(error);
            // 单行与固定队列一定放得下；释放超额回复后，按同一规则容纳错误项。
            make_room(results, evicted, line.capacity()).expect("bounded command line");
        }
        if let Err(shell::Error::ResourceLimit { evicted_results }) = &mut reply.result {
            *evicted_results = previous_count - results.len();
        }
        let reported = report(&reply);
        results.push_back(CommandResult { line, reply });
        self.selected = results.len() - 1;
        self.output_scroll = 0;
        reported
    }
}

// VecDeque 启动时已预留 COMMANDS 个槽；空闲槽仍占空间。计入所有嵌套容器的容量。
fn make_room(
    results: &mut VecDeque<CommandResult>,
    evicted: &mut u64,
    incoming: usize,
) -> Result<(), shell::Error> {
    let fixed = results.capacity() * size_of::<CommandResult>();
    if fixed + incoming > RESULT_BYTES {
        return Err(shell::Error::ResourceLimit { evicted_results: 0 });
    }
    let mut bytes = fixed + incoming + results.iter().map(result_bytes).sum::<usize>();
    while results.len() >= COMMANDS || bytes > RESULT_BYTES {
        let oldest = results
            .pop_front()
            .expect("incoming result fits empty queue");
        bytes -= result_bytes(&oldest);
        *evicted = evicted.saturating_add(1);
    }
    Ok(())
}

fn path_bytes(path: Option<&Path>) -> usize {
    path.map_or(0, |p| p.capacity())
}
fn reply_bytes(r: &shell::Reply) -> usize {
    match &r.result {
        Ok(shell::Output::History(rows)) => rows.allocated_bytes(),
        Ok(shell::Output::Table(table)) => table.allocated_bytes(),
        Ok(shell::Output::Directory(path) | shell::Output::Removed(path)) => path.capacity(),
        Ok(shell::Output::Files(p)) => {
            p.directory.capacity()
                + p.entries.capacity() * core::mem::size_of::<FileEntry>()
                + p.entries
                    .iter()
                    .map(|e| e.name.capacity() + e.reference.path.capacity())
                    .sum::<usize>()
                + p.next.as_ref().map_or(0, |c| c.directory.path.capacity())
        }
        Ok(shell::Output::Preview(preview)) => preview.bytes().len(),
        Ok(shell::Output::Bytes { bytes, .. }) => bytes.capacity(),
        Ok(shell::Output::Created(r) | shell::Output::Overwritten(r)) => r.path.capacity(),
        Ok(
            shell::Output::Renamed { source, target }
            | shell::Output::Copied { source, target, .. },
        ) => path_bytes(Some(source)) + path_bytes(Some(&target.path)),
        Ok(shell::Output::Operations { records, .. }) => {
            records.capacity() * core::mem::size_of::<OperationRecord>()
                + records
                    .iter()
                    .map(OperationRecord::path_bytes)
                    .sum::<usize>()
        }
        Ok(shell::Output::Explanation { record, events, .. }) => {
            record.path_bytes() + events.capacity() * core::mem::size_of::<OperationEvent>()
        }
        Err(shell::Error::Service(e)) => e.path_bytes(),
        Err(shell::Error::Parse(shell::parser::ParseError::Query(e))) => e.token.capacity(),
        _ => 0,
    }
}
pub(super) fn result_bytes(r: &CommandResult) -> usize {
    r.line.capacity() + reply_bytes(&r.reply)
}
