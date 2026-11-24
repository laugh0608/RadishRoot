//! 文件区和图形终端共享状态；只经 FileService / Shell 执行领域请求。
mod changes;
mod mutations;
mod navigation;
mod render;
pub mod replay;
mod text;
use crate::{
    input::{Event, KeyCode, Modifiers, Phase},
    services::{self, *},
    shell::{
        self, Shell,
        editor::{Edit, Editor, Recall},
    },
    surface::Geometry,
};
use alloc::{collections::VecDeque, format, string::String};
pub use changes::{UpdateReason, UpdateState};
use core::fmt::Write;
use embedded_graphics::prelude::Point;
use mutations::{FileDialog, FileMessage};
pub use render::Layout;
use services::path::Path;
pub use text::Text;

pub const COMMANDS: usize = 16;
pub const RESULT_BYTES: usize = 512 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Files,
    Refresh,
    NextPage,
    FilesUp,
    FilesDown,
    FilePath,
    ParentDirectory,
    OpenDirectory,
    PreviewFile,
    OpenTerminal,
    FileDetails,
    Input,
    PreviousResult,
    NextResult,
    OutputUp,
    OutputDown,
    Details,
    Panels,
    CloseDetails,
    DetailsUp,
    DetailsDown,
    NewDirectory,
    DeleteEntry,
    RenameEntry,
    CopyEntry,
    DialogInput,
    DialogCancel,
    DialogConfirm,
}
impl Focus {
    fn in_dialog(self) -> bool {
        matches!(
            self,
            Self::DialogInput | Self::DialogCancel | Self::DialogConfirm
        )
    }
}
const FOCUS: [Focus; 28] = [
    Focus::Files,
    Focus::Refresh,
    Focus::NextPage,
    Focus::ParentDirectory,
    Focus::OpenDirectory,
    Focus::PreviewFile,
    Focus::FilesUp,
    Focus::FilesDown,
    Focus::FilePath,
    Focus::OpenTerminal,
    Focus::FileDetails,
    Focus::Input,
    Focus::PreviousResult,
    Focus::NextResult,
    Focus::OutputUp,
    Focus::OutputDown,
    Focus::Details,
    Focus::Panels,
    Focus::CloseDetails,
    Focus::DetailsUp,
    Focus::DetailsDown,
    Focus::NewDirectory,
    Focus::DeleteEntry,
    Focus::RenameEntry,
    Focus::CopyEntry,
    Focus::DialogInput,
    Focus::DialogCancel,
    Focus::DialogConfirm,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Ready,
    Executing,
    InputReset,
    InputFull,
    InputUnavailable,
    IdentityExhausted,
}
#[derive(Debug, PartialEq, Eq)]
enum Intent {
    List(bool),
    Navigate(String),
    OpenTerminal,
    CreateDirectory(String),
    Remove(FileRef),
    Rename {
        source: FileRef,
        destination: String,
    },
    Copy {
        source: FileRef,
        destination: String,
    },
    LookupCopyTarget {
        source: FileRef,
        destination: String,
    },
    OverwriteCopy {
        source: FileRef,
        target: FileRef,
    },
    Command,
    Details(OperationId),
    Preview(FileRef),
}
pub struct CommandResult {
    pub line: String,
    pub reply: shell::Reply,
}
pub struct View {
    geometry: Geometry,
    pub editor: Editor,
    shell: Shell,
    directory: Path,
    path_editor: Editor,
    path_rejected: bool,
    file_message: Option<(Option<OperationId>, FileMessage)>,
    dialog: Option<FileDialog>,
    pub page: Result<ListPage, shell::Error>,
    pub list_operation: Option<OperationId>,
    pub list_generation: u64,
    pub volume: Option<VolumeInfo>,
    pub results: VecDeque<CommandResult>,
    pub evicted: u64,
    pub selected: usize,
    pub file_row: usize,
    pub file_scroll: usize,
    pub output_scroll: usize,
    pub detail_scroll: usize,
    pub details: Option<shell::Reply>,
    preview_path: Option<Path>,
    pub focus: Focus,
    pub notice: Notice,
    pub pointer: Point,
    pub left: bool,
    pub modifiers: Modifiers,
    pressed: Option<(Focus, Option<usize>)>,
    pending: Option<Intent>,
    submitted: Option<String>,
    input_rejected: bool,
    pub events: u64,
    pub releases: u64,
    pub button_releases: u64,
    pub resets: u64,
    pub single: bool,
    pub terminal: bool,
    dirty: bool,
    subscription: Option<changes::Subscription>,
    refresh: Option<changes::Refresh>,
    pub update: UpdateState,
    pub change_operation: Option<OperationId>,
    pub power: services::power::State,
    pub power_error: Option<SystemError>,
}
impl View {
    #[cfg(not(target_os = "none"))]
    pub fn new(geometry: Geometry) -> Self {
        Self::with_shell(geometry, Shell::new())
    }
    pub fn with_shell(geometry: Geometry, shell: Shell) -> Self {
        Self {
            geometry,
            editor: Editor::new(),
            shell,
            directory: Path::root(),
            path_editor: Editor::path(),
            path_rejected: false,
            file_message: None,
            dialog: None,
            page: Ok(ListPage {
                directory: Path::root(),
                entries: alloc::vec![],
                next: None,
            }),
            list_operation: None,
            list_generation: 0,
            volume: None,
            results: VecDeque::new(),
            evicted: 0,
            selected: 0,
            file_row: 0,
            file_scroll: 0,
            output_scroll: 0,
            detail_scroll: 0,
            details: None,
            preview_path: None,
            focus: Focus::Input,
            notice: Notice::Executing,
            pointer: Point::new(geometry.width() as i32 / 2, geometry.height() as i32 / 2),
            left: false,
            modifiers: Modifiers::default(),
            pressed: None,
            pending: Some(Intent::List(false)),
            submitted: None,
            input_rejected: false,
            events: 0,
            releases: 0,
            button_releases: 0,
            resets: 0,
            single: geometry.width() < 800 || geometry.height() < 600,
            terminal: true,
            dirty: true,
            subscription: None,
            refresh: None,
            update: UpdateState::Idle,
            change_operation: None,
            power: services::power::State::Running,
            power_error: None,
        }
    }
    pub fn geometry(&self) -> Geometry {
        self.geometry
    }
    pub fn dirty(&self) -> bool {
        self.dirty
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some() || self.refresh.is_some()
    }
    pub fn unavailable(&mut self) {
        self.event(Event::InputReset);
        self.notice = Notice::InputUnavailable;
    }
    fn schedule(&mut self, intent: Intent) {
        if self.pending.is_none() {
            self.pending = Some(intent);
            self.notice = Notice::Executing;
            self.dirty = true;
        }
    }
    /// 调用者必须先绘制 Executing；每轮至多执行一个已有服务界限内的请求。
    pub fn execute_pending<B: Backend>(&mut self, files: &mut FileService<B>) {
        let Some(intent) = self.pending.take() else {
            self.refresh_step(files);
            self.observe_changes(files);
            return;
        };
        self.notice = Notice::Ready;
        match intent {
            Intent::List(next) => {
                self.refresh = None;
                self.update = UpdateState::Idle;
                self.change_operation = None;
                self.file_message = None;
                let cursor = if next {
                    self.page.as_ref().ok().and_then(|p| p.next.as_ref())
                } else {
                    None
                };
                let (operation, page) = navigation::list(files, &self.directory, ".", cursor);
                self.install_page(operation, page, files.generation());
            }
            Intent::Navigate(path) => self.navigate(files, &path),
            Intent::OpenTerminal => self.open_terminal(files),
            Intent::CreateDirectory(path) => {
                self.mutate(files, Request::CreateDirectory { path: &path })
            }
            Intent::Remove(reference) => self.mutate(
                files,
                Request::Remove {
                    path: reference.path.as_str(),
                    reference: Some(&reference),
                },
            ),
            Intent::Rename {
                source,
                destination,
            } => self.mutate(
                files,
                Request::Rename {
                    source: source.path.as_str(),
                    destination: &destination,
                    reference: Some(&source),
                },
            ),
            Intent::Copy {
                source,
                destination,
            } => self.copy_file(files, source, destination),
            Intent::LookupCopyTarget {
                source,
                destination,
            } => self.lookup_copy_target(files, source, &destination),
            Intent::OverwriteCopy { source, target } => self.mutate(
                files,
                Request::Copy {
                    source: source.path.as_str(),
                    destination: target.path.as_str(),
                    reference: Some(&source),
                    overwrite: Overwrite::Confirmed(&target),
                },
            ),
            Intent::Command => {
                let line = self.submitted.take().expect("submitted command intent");
                match self.shell.execute(&line, files) {
                    Ok(reply) => {
                        // 服务边界限制单个结果；最多保留 16 个结果，旧快照不会被刷新改写。
                        while self.results.len() == COMMANDS
                            || self.results.iter().map(result_bytes).sum::<usize>()
                                + reply_bytes(&reply)
                                + line.capacity()
                                > RESULT_BYTES
                        {
                            if self.results.is_empty() {
                                break;
                            }
                            self.results.pop_front();
                            self.evicted = self.evicted.saturating_add(1);
                        }
                        self.results.push_back(CommandResult { line, reply });
                        self.selected = self.results.len() - 1;
                        self.output_scroll = 0;
                    }
                    Err(_) => self.notice = Notice::IdentityExhausted,
                }
            }
            Intent::Details(id) => {
                self.preview_path = None;
                self.details = Some(match self.shell.explain(id, files) {
                    Ok(reply) => reply,
                    Err(code) => shell::Reply {
                        command_id: 0,
                        operation_id: None,
                        result: Err(shell::Error::ServiceIdentity(code)),
                    },
                });
                self.detail_scroll = 0;
                self.focus = Focus::CloseDetails;
            }
            Intent::Preview(reference) => {
                self.preview_path = Some(reference.path.clone());
                self.details = Some(match self.shell.preview_file(reference, files) {
                    Ok(reply) => reply,
                    Err(code) => shell::Reply {
                        command_id: 0,
                        operation_id: None,
                        result: Err(shell::Error::ServiceIdentity(code)),
                    },
                });
                self.detail_scroll = 0;
                self.focus = Focus::CloseDetails;
                self.scroll_file_into_view();
            }
        }
        self.volume = Some(files.volume());
        self.observe_changes(files);
        self.dirty = true;
    }
    fn visible(&self, focus: Focus) -> bool {
        focus.in_dialog() == self.dialog.is_some()
            && Layout::new(self).controls.iter().any(|(f, _)| *f == focus)
    }
    fn tab(&mut self, backwards: bool) {
        let start = FOCUS.iter().position(|f| *f == self.focus).unwrap();
        for step in 1..=FOCUS.len() {
            let at = if backwards {
                (start + FOCUS.len() - step) % FOCUS.len()
            } else {
                (start + step) % FOCUS.len()
            };
            if self.visible(FOCUS[at]) {
                self.focus_control(FOCUS[at]);
                break;
            }
        }
    }
    fn activate(&mut self, focus: Focus) {
        if self.pending.is_some() || focus.in_dialog() != self.dialog.is_some() {
            return;
        }
        match focus {
            Focus::Refresh => self.schedule(Intent::List(false)),
            Focus::FilePath => {
                if self.path_rejected {
                    self.reset_path_input();
                    self.notice = Notice::Ready;
                } else {
                    self.schedule(Intent::Navigate(String::from(self.path_editor.text())));
                }
            }
            Focus::ParentDirectory if !self.directory.is_root() => {
                self.schedule(Intent::Navigate(String::from("..")));
            }
            Focus::ParentDirectory => (),
            Focus::OpenDirectory => {
                if let Some(path) = self.selected_directory() {
                    self.schedule(Intent::Navigate(String::from(path.as_str())));
                }
            }
            Focus::PreviewFile => {
                if let Some(entry) = self.selected_file() {
                    self.schedule(Intent::Preview(entry.reference.clone()));
                }
            }
            Focus::OpenTerminal => self.schedule(Intent::OpenTerminal),
            Focus::FileDetails => self.open_file_details(),
            Focus::NewDirectory => self.show_dialog(FileDialog::NewDirectory),
            Focus::DeleteEntry => {
                if let Some(entry) = self.selected_entry() {
                    self.show_dialog(FileDialog::Delete(entry.reference.clone()));
                }
            }
            Focus::RenameEntry | Focus::CopyEntry => {
                if let Some(entry) = self.selected_file() {
                    let reference = entry.reference.clone();
                    self.show_dialog(if focus == Focus::RenameEntry {
                        FileDialog::Rename(reference)
                    } else {
                        FileDialog::Copy(reference)
                    });
                }
            }
            Focus::DialogInput | Focus::DialogConfirm => self.confirm_dialog(),
            Focus::DialogCancel => self.close_dialog(),
            Focus::NextPage => {
                if self.refresh.is_none() && self.page.as_ref().is_ok_and(|p| p.next.is_some()) {
                    self.schedule(Intent::List(true));
                }
            }
            Focus::Input => {
                if self.input_rejected {
                    let _ = self.editor.apply(Edit::Cancel);
                    self.input_rejected = false;
                    self.notice = Notice::Ready;
                    return;
                }
                if let Ok(Some(line)) = self.editor.apply(Edit::Submit) {
                    self.submitted = Some(line);
                    self.schedule(Intent::Command);
                }
            }
            Focus::Files => {
                if self.selected_directory().is_some() {
                    self.activate(Focus::OpenDirectory);
                } else if self.selected_file().is_some() {
                    self.activate(Focus::PreviewFile);
                } else {
                    self.open_file_details();
                }
            }
            Focus::Details => {
                let id = self
                    .results
                    .get(self.selected)
                    .and_then(|r| match &r.reply.result {
                        Ok(shell::Output::Explanation { record, .. }) => Some(record.id),
                        _ => r.reply.operation_id,
                    });
                if let Some(id) = id {
                    self.schedule(Intent::Details(id));
                }
            }
            Focus::PreviousResult => {
                self.selected = self.selected.saturating_sub(1);
                self.output_scroll = 0;
            }
            Focus::NextResult => {
                self.selected = (self.selected + 1).min(self.results.len().saturating_sub(1));
                self.output_scroll = 0;
            }
            Focus::FilesUp => self.move_file(false),
            Focus::FilesDown => self.move_file(true),
            Focus::OutputUp => self.output_scroll = self.output_scroll.saturating_sub(5),
            Focus::OutputDown => {
                self.output_scroll =
                    (self.output_scroll + 5).min(self.output_text().lines.len().saturating_sub(1))
            }
            Focus::DetailsUp => {
                self.detail_scroll = self.detail_scroll.saturating_sub(self.detail_step());
            }
            Focus::DetailsDown => {
                let next = self.detail_scroll + self.detail_step();
                let last = if self.preview_path.is_some() {
                    self.detail_window(next, 1).last_row()
                } else {
                    self.detail_text().last_row()
                };
                self.detail_scroll = next.min(last);
            }
            Focus::CloseDetails => {
                self.details = None;
                let was_preview = self.preview_path.take().is_some();
                self.focus = match (self.single, self.terminal, was_preview) {
                    (true, false, _) | (false, _, true) => Focus::Files,
                    _ => Focus::Input,
                };
            }
            Focus::Panels => {
                if self.geometry.width() >= 800 && self.geometry.height() >= 600 {
                    if !self.single {
                        self.single = true;
                        self.terminal = true;
                    } else if self.terminal {
                        self.terminal = false;
                    } else {
                        self.single = false;
                    }
                } else {
                    self.terminal = !self.terminal;
                }
                self.focus = if self.terminal {
                    Focus::Input
                } else {
                    Focus::Files
                };
            }
        }
    }
    fn move_file(&mut self, down: bool) {
        let n = self.page.as_ref().map_or(0, |p| p.entries.len());
        self.file_row = if down {
            (self.file_row + 1).min(n.saturating_sub(1))
        } else {
            self.file_row.saturating_sub(1)
        };
        self.scroll_file_into_view();
    }
    fn detail_step(&self) -> usize {
        if self.preview_path.is_some() {
            Layout::new(self).detail_rows().min(5)
        } else {
            5
        }
    }
    fn scroll_file_into_view(&mut self) {
        let rows = Layout::new(self).file_rows();
        if self.file_row < self.file_scroll {
            self.file_scroll = self.file_row;
        }
        if self.file_row >= self.file_scroll + rows {
            self.file_scroll = self.file_row + 1 - rows;
        }
    }
    pub fn event(&mut self, event: Event) {
        self.events = self.events.saturating_add(1);
        self.dirty = true;
        match event {
            Event::InputReset => {
                if self.dialog.is_some() {
                    self.close_dialog();
                } else {
                    self.input_rejected = false;
                    let _ = self.editor.apply(Edit::Cancel);
                }
                if self.focus == Focus::FilePath {
                    self.reset_path_input();
                }
                if matches!(
                    self.pending,
                    Some(Intent::Command | Intent::Navigate(_) | Intent::OpenTerminal)
                ) {
                    self.pending = None;
                    self.submitted = None;
                }
                self.left = false;
                self.pressed = None;
                self.modifiers = Modifiers::default();
                self.notice = Notice::InputReset;
                self.resets = self.resets.saturating_add(1);
            }
            Event::PointerMove { dx, dy } => {
                self.pointer.x =
                    (self.pointer.x + i32::from(dx)).clamp(0, self.geometry.width() as i32 - 1);
                self.pointer.y =
                    (self.pointer.y + i32::from(dy)).clamp(0, self.geometry.height() as i32 - 1);
            }
            Event::PointerButton { down } => {
                let layout = Layout::new(self);
                let hit = layout.hit(self.pointer).map(|focus| {
                    let row = match focus {
                        Focus::Files => layout.file_row_at(self, self.pointer),
                        Focus::OpenDirectory
                        | Focus::PreviewFile
                        | Focus::DeleteEntry
                        | Focus::RenameEntry
                        | Focus::CopyEntry => Some(self.file_row),
                        _ => None,
                    };
                    (focus, row)
                });
                if down && !self.left {
                    self.pressed = hit;
                    if let Some((focus, _)) = hit {
                        self.focus_control(focus);
                    }
                }
                if !down && self.left {
                    self.button_releases = self.button_releases.saturating_add(1);
                    if hit == self.pressed
                        && let Some((focus, row)) = hit
                    {
                        match focus {
                            Focus::Files => {
                                if let Some(row) = row {
                                    self.file_row = row;
                                } else {
                                    self.open_file_details();
                                }
                            }
                            Focus::FilePath | Focus::DialogInput => (),
                            _ => self.activate(focus),
                        }
                    }
                    self.pressed = None;
                }
                self.left = down;
            }
            Event::Text(c) if self.pending.is_none() => {
                let (editor, rejected) = match self.focus {
                    Focus::Input => (&mut self.editor, &mut self.input_rejected),
                    Focus::FilePath | Focus::DialogInput => {
                        (&mut self.path_editor, &mut self.path_rejected)
                    }
                    _ => return,
                };
                if !*rejected && editor.apply(Edit::Insert(c)).is_err() {
                    self.notice = Notice::InputFull;
                    *rejected = true;
                }
            }
            Event::Key {
                code,
                phase,
                modifiers,
            } => {
                self.modifiers = modifiers;
                if phase == Phase::Release {
                    self.releases = self.releases.saturating_add(1);
                    return;
                }
                match code {
                    KeyCode::Tab => self.tab(modifiers.shift),
                    KeyCode::Escape if self.dialog.is_some() => self.close_dialog(),
                    KeyCode::Escape if self.preview_path.is_some() => {
                        self.activate(Focus::CloseDetails);
                    }
                    KeyCode::Escape if self.focus == Focus::FilePath => {
                        self.focus_control(Focus::Files);
                    }
                    KeyCode::Escape => {
                        if self.input_rejected {
                            self.notice = Notice::Ready;
                        }
                        self.input_rejected = false;
                        let _ = self.editor.apply(Edit::Cancel);
                        self.details = None;
                        self.focus = if self.single && !self.terminal {
                            Focus::Files
                        } else {
                            Focus::Input
                        };
                    }
                    KeyCode::Return | KeyCode::NumpadEnter if phase == Phase::Press => {
                        self.activate(self.focus);
                    }
                    KeyCode::ArrowUp if self.focus == Focus::Files => self.move_file(false),
                    KeyCode::ArrowDown if self.focus == Focus::Files => self.move_file(true),
                    KeyCode::Home | KeyCode::End
                        if self.preview_path.is_some()
                            && matches!(
                                self.focus,
                                Focus::CloseDetails | Focus::DetailsUp | Focus::DetailsDown
                            ) =>
                    {
                        self.detail_scroll = if code == KeyCode::Home {
                            0
                        } else {
                            self.detail_window(usize::MAX, 1)
                                .last_row()
                                .saturating_sub(Layout::new(self).detail_rows() - 1)
                        };
                    }
                    _ if matches!(
                        self.focus,
                        Focus::Input | Focus::FilePath | Focus::DialogInput
                    ) && self.pending.is_none() =>
                    {
                        if self.focus == Focus::Input
                            && self.input_rejected
                            && !(code == KeyCode::C && modifiers.control)
                        {
                            return;
                        }
                        let edit = match code {
                            KeyCode::Backspace => Some(Edit::Backspace),
                            KeyCode::Delete => Some(Edit::Delete),
                            KeyCode::ArrowLeft => Some(Edit::Left),
                            KeyCode::ArrowRight => Some(Edit::Right),
                            KeyCode::Home => Some(Edit::Home),
                            KeyCode::End => Some(Edit::End),
                            KeyCode::ArrowUp if self.focus == Focus::Input => {
                                self.editor.recall(Recall::Previous, self.shell.history());
                                None
                            }
                            KeyCode::ArrowDown if self.focus == Focus::Input => {
                                self.editor.recall(Recall::Next, self.shell.history());
                                None
                            }
                            KeyCode::C if modifiers.control => Some(Edit::Cancel),
                            _ => None,
                        };
                        if let Some(edit) = edit {
                            if self.focus != Focus::Input {
                                if edit == Edit::Cancel && self.focus == Focus::FilePath {
                                    self.reset_path_input();
                                    self.notice = Notice::Ready;
                                } else {
                                    if edit == Edit::Cancel {
                                        self.path_rejected = false;
                                        self.notice = Notice::Ready;
                                    }
                                    let _ = self.path_editor.apply(edit);
                                }
                            } else {
                                if edit == Edit::Cancel {
                                    self.input_rejected = false;
                                    self.notice = Notice::Ready;
                                }
                                let _ = self.editor.apply(edit);
                            }
                        }
                    }
                    _ => (),
                }
            }
            _ => (),
        }
    }
    pub fn output_text(&self) -> Text {
        let layout = Layout::new(self);
        let mut text = Text::new(layout.output_columns());
        if let Some(r) = self.results.get(self.selected) {
            let _ = writeln!(text, "> {}", r.line);
            describe(&mut text, &r.reply);
        } else {
            let _ = writeln!(
                text,
                "Type help, then Enter.\nBuilt-in commands; /data is shared."
            );
        }
        text
    }
    pub fn detail_text(&self) -> Text {
        let layout = Layout::new(self);
        if self.preview_path.is_some() {
            self.detail_window(self.detail_scroll, layout.detail_rows())
        } else {
            let mut text = Text::new(layout.detail_columns());
            if let Some(reply) = &self.details {
                describe(&mut text, reply);
            }
            text
        }
    }
    fn detail_window(&self, scroll: usize, rows: usize) -> Text {
        let mut text = Text::window(Layout::new(self).detail_columns(), scroll, rows);
        if let Some(path) = &self.preview_path {
            let _ = writeln!(text, "{}", path.as_str());
            if !path.as_str().is_ascii() {
                let _ = writeln!(text, "Name uses display placeholders for missing glyphs.");
            }
        }
        if let Some(reply) = &self.details {
            describe(&mut text, reply);
        }
        text
    }
}
fn describe(text: &mut Text, reply: &shell::Reply) {
    if let Some(id) = reply.operation_id {
        let _ = writeln!(
            text,
            "Operation {:032x}:{}",
            u128::from_be_bytes(id.boot.0),
            id.sequence
        );
    }
    match &reply.result {
        Err(shell::Error::Service(e)) => {
            let _ = writeln!(text, "FAILED {:?} at {:?}", e.code, e.stage);
            if let Some(source) = &e.source {
                let _ = writeln!(text, "Source: {}", source.as_str());
            }
            let _ = writeln!(
                text,
                "Target: {:?}\nCause: {:?}\nEffects: {:?}",
                e.object.as_ref().map(Path::as_str),
                e.cause,
                e.partial_effect
            );
        }
        Err(e) => {
            let _ = writeln!(text, "FAILED {e:?}");
        }
        Ok(shell::Output::Synced) => {
            let _ = writeln!(text, "SYNCED: filesystem closed; device flush confirmed.");
        }
        Ok(shell::Output::PowerPrepared(action)) => {
            let _ = writeln!(
                text,
                "PREPARED {action:?}: sync confirmed; power is not complete.\nSee live power state and original operation details."
            );
        }
        Ok(shell::Output::Help) => {
            for c in shell::parser::COMMANDS {
                let _ = writeln!(text, "{}", c.usage);
            }
        }
        Ok(shell::Output::Directory(path)) => {
            let _ = writeln!(text, "{}", path.as_str());
        }
        Ok(shell::Output::Files(page)) => {
            let _ = writeln!(
                text,
                "Files: {}  more={}",
                page.entries.len(),
                page.next.is_some()
            );
            for e in &page.entries {
                let _ = writeln!(text, "{}  {:?}  {:?}", e.name, e.kind, e.size_bytes);
            }
        }
        Ok(shell::Output::Bytes { bytes, eof, offset }) => {
            let _ = writeln!(text, "Bytes: {} offset={offset} eof={eof}", bytes.len());
            if let Ok(s) = core::str::from_utf8(bytes) {
                let _ = writeln!(text, "Text (display projection):\n{s}");
            }
            let _ = writeln!(text, "Raw hex:");
            for chunk in bytes.chunks(16) {
                for b in chunk {
                    let _ = write!(text, "{b:02x} ");
                }
                let _ = writeln!(text);
            }
        }
        Ok(shell::Output::Preview(preview)) => {
            let _ = writeln!(text, "Previewed {} bytes", preview.bytes().len());
            if preview.truncated {
                let _ = writeln!(text, "Truncated: only the first 64 KiB were read.");
            }
            match preview.kind() {
                shell::PreviewKind::Text => {
                    let content = preview.text().expect("text preview");
                    if content.is_empty() {
                        let _ = writeln!(text, "Empty file.");
                    } else {
                        if !content.is_ascii() {
                            let _ = writeln!(text, "Text uses '?' for missing glyphs.");
                        }
                        text.preview_content(content);
                    }
                }
                shell::PreviewKind::Binary => {
                    let _ = writeln!(text, "Text preview unavailable: binary data.");
                }
                shell::PreviewKind::InvalidUtf8 => {
                    let _ = writeln!(text, "Text preview unavailable: invalid UTF-8.");
                }
            }
        }
        Ok(shell::Output::Created(r)) => {
            let _ = writeln!(
                text,
                "SUCCEEDED: {}\nAll writeback stages confirmed.",
                r.path.as_str()
            );
        }
        Ok(shell::Output::Removed(path)) => {
            let _ = writeln!(text, "Removed {}", path.as_str());
        }
        Ok(shell::Output::Renamed { source, target }) => {
            let _ = writeln!(
                text,
                "Renamed {}\nTo {}",
                source.as_str(),
                target.path.as_str()
            );
        }
        Ok(shell::Output::Copied {
            source,
            target,
            bytes,
            overwritten,
        }) => {
            let verb = if *overwritten { "Overwrote" } else { "Copied" };
            let _ = writeln!(
                text,
                "{verb} {}\n{bytes} bytes from {}",
                target.path.as_str(),
                source.as_str()
            );
        }
        Ok(shell::Output::Overwritten(target)) => {
            let _ = writeln!(
                text,
                "Overwrote {}\nAll writeback stages confirmed.",
                target.path.as_str()
            );
        }
        Ok(shell::Output::Operations { records, evicted }) => {
            let _ = writeln!(text, "Operations (evicted={evicted}):");
            for r in records {
                let _ = writeln!(
                    text,
                    "{:032x}:{} {:?} {:?} {:?}",
                    u128::from_be_bytes(r.id.boot.0),
                    r.id.sequence,
                    r.status,
                    r.stage,
                    r.target.as_ref().map(Path::as_str)
                );
            }
        }
        Ok(shell::Output::Explanation {
            record,
            events,
            events_evicted,
        }) => {
            let _ = writeln!(
                text,
                "Operation {:032x}:{}\n{:?} at {:?}; last={:?}",
                u128::from_be_bytes(record.id.boot.0),
                record.id.sequence,
                record.status,
                record.stage,
                record.last_completed,
            );
            if let Some(source) = &record.source {
                let _ = writeln!(text, "Source: {}", source.as_str());
            }
            let _ = writeln!(
                text,
                "Target: {:?}\nEffects: {:?}\nError: {:?}\nEvents evicted: {events_evicted}",
                record.target.as_ref().map(Path::as_str),
                record.partial_effect,
                record.error
            );
            if let Some(total) = record.total_bytes {
                let _ = writeln!(
                    text,
                    "Copied {} / {total} bytes",
                    record.partial_effect.written_bytes
                );
            }
            for e in events {
                let _ = writeln!(text, "{} {:?} {:?}", e.seq, e.stage, e.status);
            }
        }
    }
}

// 将字符串按最多双倍分配保守计入；Vec 元素容量和内联结构另计，避免只按条数限额。
fn path_bytes(path: Option<&Path>) -> usize {
    path.map_or(0, |p| p.as_str().len() * 2)
}
fn error_bytes(error: &SystemError) -> usize {
    path_bytes(error.object.as_ref()) + path_bytes(error.source.as_ref())
}
fn record_bytes(r: &OperationRecord) -> usize {
    path_bytes(r.target.as_ref())
        + path_bytes(r.source.as_ref())
        + r.error.as_ref().map_or(0, error_bytes)
}
fn reply_bytes(r: &shell::Reply) -> usize {
    core::mem::size_of::<shell::Reply>()
        + match &r.result {
            Ok(shell::Output::Directory(path) | shell::Output::Removed(path)) => {
                path.as_str().len()
            }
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
            Ok(shell::Output::Created(r) | shell::Output::Overwritten(r)) => {
                r.path.as_str().len() * 2
            }
            Ok(
                shell::Output::Renamed { source, target }
                | shell::Output::Copied { source, target, .. },
            ) => path_bytes(Some(source)) + path_bytes(Some(&target.path)),
            Ok(shell::Output::Operations { records, .. }) => {
                records.capacity() * core::mem::size_of::<OperationRecord>()
                    + records.iter().map(record_bytes).sum::<usize>()
            }
            Ok(shell::Output::Explanation { record, events, .. }) => {
                record_bytes(record) + events.capacity() * core::mem::size_of::<OperationEvent>()
            }
            Err(shell::Error::Service(e)) => error_bytes(e),
            _ => 0,
        }
}
fn result_bytes(r: &CommandResult) -> usize {
    r.line.capacity() + reply_bytes(&r.reply)
}

#[cfg(test)]
mod tests;
