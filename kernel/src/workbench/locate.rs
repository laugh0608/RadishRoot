//! 终端快照到文件区的显式定位。逐页查询，命中前不替换用户正在查看的页。
use super::*;

pub(super) struct Target<'a> {
    pub reference: &'a FileRef,
    pub name: &'a str,
    pub count: usize,
}
struct Search {
    command_id: u64,
    record: usize,
    cursor: Option<ListCursor>,
}
#[derive(Debug)]
pub(super) enum Feedback {
    Foreign,
    Stale,
    Missing(OperationId),
    Failed(Option<OperationId>, shell::Error),
}
impl Feedback {
    pub(super) fn label(&self) -> String {
        match self {
            Self::Foreign => String::from("Locate: different boot or volume."),
            Self::Stale => String::from("Stale reference. List again and reselect."),
            Self::Missing(_) => String::from("Locate: original path is gone."),
            Self::Failed(_, shell::Error::Service(e)) => {
                format!("Locate: {:?} at {:?} ({:?})", e.code, e.stage, e.cause)
            }
            Self::Failed(_, e) => format!("Locate: {e:?}"),
        }
    }
    pub(super) fn query(&self) -> Option<OperationId> {
        match self {
            Self::Missing(id) => Some(*id),
            Self::Failed(id, _) => *id,
            _ => None,
        }
    }
}
#[derive(Default)]
pub(super) struct Locate {
    pub record: usize,
    search: Option<Search>,
    pub feedback: Option<Feedback>,
    pub source_operation: Option<OperationId>,
}
impl Locate {
    pub fn searching(&self) -> bool {
        self.search.is_some()
    }
    pub fn cancel(&mut self) {
        self.search = None;
    }
}

impl View {
    pub(super) fn locate_target(&self) -> Option<Target<'_>> {
        let reply = &self.results.get(self.selected)?.reply;
        let reference = match reply.result.as_ref().ok()? {
            shell::Output::Files(page) => {
                let e = page.entries.get(self.locate.record)?;
                return Some(Target {
                    reference: &e.reference,
                    name: &e.name,
                    count: page.entries.len(),
                });
            }
            shell::Output::Created(r)
            | shell::Output::Overwritten(r)
            | shell::Output::Copied { target: r, .. }
            | shell::Output::Renamed { target: r, .. } => r,
            _ => return None,
        };
        Some(Target {
            reference,
            name: reference.path.relative().rsplit('/').next()?,
            count: 1,
        })
    }
    pub(super) fn select_record(&mut self, index: usize) {
        self.locate.record = index;
        self.locate.cancel();
        self.locate.feedback = None;
        if self
            .pressed
            .is_some_and(|(f, _)| matches!(f, Focus::Record | Focus::Locate))
        {
            self.pressed = None;
        }
    }
    pub(super) fn start_locate(&mut self) {
        if self.locate_target().is_some() {
            self.locate.feedback = None;
            self.locate.search = Some(Search {
                command_id: self.results[self.selected].reply.command_id,
                record: self.locate.record,
                cursor: None,
            });
            self.dirty = true;
        }
    }
    pub(super) fn locate_step<B: Backend>(&mut self, files: &mut FileService<B>) {
        let Some(mut search) = self.locate.search.take() else {
            return;
        };
        self.dirty = true;
        let Some(result) = self.results.get(self.selected) else {
            return;
        };
        if result.reply.command_id != search.command_id || self.locate.record != search.record {
            return;
        }
        let source = result.reply.operation_id;
        let Some(target) = self.locate_target() else {
            return;
        };
        let reference = target.reference;
        if reference.boot != files.boot_id()
            || !files.volume().is_some_and(|v| reference.volume == v.id)
        {
            self.locate.feedback = Some(Feedback::Foreign);
            return;
        }
        let generation = files.generation();
        if search
            .cursor
            .as_ref()
            .is_some_and(|c| c.directory.generation != generation)
        {
            self.locate.feedback = Some(Feedback::Stale);
            return;
        }
        let stale = reference.generation != generation;
        let parent = reference.path.parent();
        let reply = match files.execute(
            &parent,
            Request::LocatePage {
                path: ".",
                target: reference,
                cursor: search.cursor.as_ref(),
            },
        ) {
            Ok(r) => r,
            Err(code) => {
                self.locate.feedback =
                    Some(Feedback::Failed(None, shell::Error::ServiceIdentity(code)));
                return;
            }
        };
        let id = reply.operation_id;
        match reply.result {
            Ok(Output::LocatePage { mut page, row }) => {
                if let Some(row) = row {
                    if stale {
                        self.locate.feedback = Some(Feedback::Stale);
                        return;
                    }
                    self.refresh = None;
                    self.update = UpdateState::Idle;
                    self.file_message = None;
                    self.change_operation = None;
                    self.details = None;
                    self.preview_path = None;
                    self.detail_scroll = 0;
                    self.directory = page.directory.clone();
                    self.install_page(Some(id), Ok(page), generation);
                    self.locate.source_operation = source;
                    self.file_row = row;
                    if self.single {
                        self.terminal = false;
                    }
                    self.focus = Focus::Files;
                    self.scroll_file_into_view();
                } else if let Some(cursor) = page.next.take() {
                    search.cursor = Some(cursor);
                    self.locate.search = Some(search);
                } else {
                    self.locate.feedback = Some(Feedback::Missing(id));
                }
            }
            Ok(_) => unreachable!("locate service reply"),
            Err(e) if e.code == Code::NotFound => {
                self.locate.feedback = Some(Feedback::Missing(id))
            }
            Err(e) => {
                self.locate.feedback = Some(Feedback::Failed(Some(id), shell::Error::Service(e)))
            }
        }
    }
}
