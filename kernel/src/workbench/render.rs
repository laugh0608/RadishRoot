mod status;
use super::*;
use crate::{input_view::style, surface::Surface};
use alloc::vec::Vec;
use embedded_graphics::{
    mono_font::{
        MonoTextStyle,
        ascii::{FONT_6X10, FONT_10X20},
    },
    pixelcolor::Rgb888,
    prelude::*,
    primitives::Rectangle,
    text::Text as Label,
};

pub struct Layout {
    pub files: Option<Rectangle>,
    pub(super) file_scrollbar: Option<FileScrollbar>,
    pub terminal: Option<Rectangle>,
    pub output: Rectangle,
    pub input: Rectangle,
    pub detail: Option<Rectangle>,
    dialog: Option<Rectangle>,
    diagnostic_path: Option<Path>,
    pub controls: Vec<(Focus, Rectangle)>,
    pub cw: u32,
    pub row: u32,
}
impl Layout {
    pub fn new(view: &View) -> Self {
        let g = view.geometry;
        let (w, h) = (g.width(), g.height());
        let cw = if w >= 800 && h >= 600 { 10 } else { 6 };
        let row = if cw == 10 { 24 } else { 14 };
        let top = row * 3 + 8;
        let detail_height = if view.details.is_some() {
            (h / 3).max(row * 5)
        } else {
            0
        };
        let height = h.saturating_sub(top + row + 12 + detail_height);
        let left_width = if view.single { w - 16 } else { w * 2 / 5 - 12 };
        let files = (!view.single || !view.terminal).then(|| rect(8, top, left_width, height));
        let terminal = (!view.single || view.terminal).then(|| {
            let x = if view.single { 8 } else { w * 2 / 5 + 4 };
            rect(x, top, w - x - 8, height)
        });
        let mut controls = Vec::new();
        let mut file_scrollbar = None;
        controls.push((Focus::Panels, rect(w - cw * 10 - 8, 6, cw * 10, row)));
        if let Some(f) = files {
            let (x, y, fw, fh) = parts(f);
            let mutation_y = y + row * 2 + 4;
            let mutation_height = row - 4;
            let mut body = rect(x + 6, y + row * 3, fw - 12, fh.saturating_sub(row * 5));
            if let Ok(page) = &view.page {
                file_scrollbar = FileScrollbar::new(body, row, page.entries.len());
                if let Some(bar) = file_scrollbar {
                    body.size.width -= bar.track.size.width;
                }
            }
            controls.extend([
                (Focus::FilePath, rect(x + 8, y + 4, fw - 16, row)),
                (Focus::Refresh, rect(x + 6, y + row + 4, cw * 9, row)),
                (
                    Focus::NextPage,
                    rect(x + cw * 10 + 8, y + row + 4, cw * 6, row),
                ),
                (Focus::Files, body),
                (Focus::FilesUp, rect(x + 6, y + fh - row - 4, cw * 7, row)),
                (
                    Focus::FilesDown,
                    rect(x + cw * 8 + 8, y + fh - row - 4, cw * 7, row),
                ),
                (
                    Focus::OpenTerminal,
                    rect(x + fw - cw * 12 - 6, y + fh - row - 4, cw * 12, row),
                ),
                (
                    Focus::NewDirectory,
                    rect(x + 6, mutation_y, cw * 11, mutation_height),
                ),
                (
                    Focus::DiagnosticExport,
                    rect(x + cw * 31 + 4, mutation_y, cw * 6, mutation_height),
                ),
            ]);
            if view.selected_entry().is_some() {
                controls.push((
                    Focus::DeleteEntry,
                    rect(x + cw * 12 + 8, mutation_y, cw * 6, mutation_height),
                ));
            }
            if view.selected_file().is_some() {
                controls.push((
                    Focus::PreviewFile,
                    rect(
                        x + cw * 25 + 8,
                        y + row + 4,
                        (fw - cw * 25 - 14).min(cw * 8),
                        row,
                    ),
                ));
                controls.push((
                    Focus::RenameEntry,
                    rect(x + cw * 19 + 6, mutation_y, cw * 6, mutation_height),
                ));
                controls.push((
                    Focus::CopyEntry,
                    rect(x + cw * 26 + 4, mutation_y, cw * 4, mutation_height),
                ));
            }
            if !view.directory.is_root() {
                controls.push((
                    Focus::ParentDirectory,
                    rect(x + cw * 17 + 8, y + row + 4, cw * 7, row),
                ));
            }
            if view.selected_directory().is_some() {
                controls.push((
                    Focus::OpenDirectory,
                    rect(x + cw * 25 + 8, y + row + 4, cw * 4, row),
                ));
            }
            if view.file_detail_operation().is_some() {
                controls.push((
                    Focus::FileDetails,
                    rect(x + 8, y + fh - row * 2 - 4, fw - 16, row),
                ));
            }
        }
        let mut output = rect(0, 0, 1, 1);
        let mut input = rect(0, 0, 1, 1);
        if let Some(t) = terminal {
            let (x, y, tw, th) = parts(t);
            output = rect(x + 8, y + row * 3, tw - 16, th.saturating_sub(row * 6 + 8));
            input = rect(x + 8, y + th - row * 2 - 4, tw - 16, row * 2);
            controls.extend([
                (Focus::PreviousResult, rect(x + 6, y + row + 4, cw * 6, row)),
                (
                    Focus::NextResult,
                    rect(x + cw * 7 + 6, y + row + 4, cw * 6, row),
                ),
                (
                    Focus::Details,
                    rect(x + cw * 14 + 6, y + row + 4, cw * 9, row),
                ),
                (
                    Focus::OutputUp,
                    rect(x + 6, y + th - row * 3 - 6, cw * 7, row),
                ),
                (
                    Focus::OutputDown,
                    rect(x + cw * 8 + 6, y + th - row * 3 - 6, cw * 7, row),
                ),
                (Focus::Input, input),
            ]);
            if view.locate_target().is_some() {
                let y = y + row * 2 + 4;
                controls.push((Focus::Record, rect(x + 8, y, tw - cw * 8 - 20, row - 4)));
                controls.push((Focus::Locate, rect(x + tw - cw * 8 - 8, y, cw * 8, row - 4)));
            }
        }
        let detail = (detail_height > 0)
            .then(|| rect(8, h - row - detail_height - 8, w - 16, detail_height));
        if let Some(d) = detail {
            let (x, y, dw, _) = parts(d);
            controls.extend([
                (
                    Focus::CloseDetails,
                    rect(x + dw - cw * 8 - 6, y + 4, cw * 8, row),
                ),
                (
                    Focus::DetailsUp,
                    rect(x + dw - cw * 25 - 6, y + 4, cw * 7, row),
                ),
                (
                    Focus::DetailsDown,
                    rect(x + dw - cw * 17 - 6, y + 4, cw * 8, row),
                ),
            ]);
        }
        let diagnostic_path = match &view.dialog {
            Some(FileDialog::DiagnosticExport) => view.diagnostic_target(),
            Some(FileDialog::DiagnosticOverwrite { path }) => Some(path.clone()),
            _ => None,
        };
        let dialog = view.dialog.as_ref().map(|dialog| {
            let mut width = (w - 24).min(cw * 48);
            let mut height = row * 6 + 8;
            // 长目标先扩宽再增加换行空间，保证确认前可复核规范化路径。
            if let Some(path) = &diagnostic_path {
                let chars = path.as_str().chars().count() as u32;
                if chars > (width - 16) / cw * 2 {
                    width = w - 24;
                    let rows = chars.div_ceil((width - 16) / cw).max(2);
                    height = ((rows + 4) * row + 8).min(h - 16);
                }
            }
            let x = (w - width) / 2;
            let y = (h - height) / 2;
            if dialog.accepts_path() {
                controls.push((
                    Focus::DialogInput,
                    rect(x + 8, y + height - 8 - row * 3, width - 16, row),
                ));
            }
            controls.extend([
                (
                    Focus::DialogCancel,
                    rect(x + width - cw * 20 - 12, y + height - row - 8, cw * 8, row),
                ),
                (
                    Focus::DialogConfirm,
                    rect(x + width - cw * 11 - 8, y + height - row - 8, cw * 11, row),
                ),
            ]);
            rect(x, y, width, height)
        });
        Self {
            files,
            file_scrollbar,
            terminal,
            output,
            input,
            detail,
            dialog,
            diagnostic_path,
            controls,
            cw,
            row,
        }
    }
    pub fn hit(&self, point: Point) -> Option<Focus> {
        self.controls
            .iter()
            .rev()
            .find(|(focus, r)| focus.in_dialog() == self.dialog.is_some() && r.contains(point))
            .map(|(f, _)| *f)
    }
    pub fn file_rows(&self) -> usize {
        self.controls
            .iter()
            .find(|(f, _)| *f == Focus::Files)
            .map_or(1, |(_, r)| (r.size.height / self.row).max(1) as usize)
    }
    pub(super) fn file_offset(&self, view: &View) -> usize {
        self.file_scrollbar
            .map_or(0, |bar| view.file_scroll.min(bar.max_scroll))
    }
    pub(super) fn file_row_at(&self, view: &View, point: Point) -> Option<usize> {
        let (_, body) = self.controls.iter().find(|(f, _)| *f == Focus::Files)?;
        if !body.contains(point) {
            return None;
        }
        let visible_row = (point.y - body.top_left.y) as usize / self.row as usize;
        let row = self.file_offset(view) + visible_row;
        (visible_row < self.file_rows() && row < view.page.as_ref().ok()?.entries.len())
            .then_some(row)
    }
    pub(super) fn output_rows(&self) -> usize {
        (self.output.size.height / self.row).max(1) as usize
    }
    pub(super) fn output_record_at(&self, view: &View, point: Point) -> Option<usize> {
        if self.dialog.is_some()
            || self.terminal.is_none()
            || !self.output.contains(point)
            || !matches!(
                view.results.get(view.selected)?.reply.result,
                Ok(shell::Output::Files(_))
            )
        {
            return None;
        }
        let row = (point.y - self.output.top_left.y) as usize / self.row as usize;
        if row >= self.output_rows() {
            return None;
        }
        view.output_window(self, view.output_scroll)
            .file_at(view.output_scroll + row)
    }
    pub fn output_columns(&self) -> usize {
        (self.output.size.width / self.cw).max(1) as usize
    }
    pub fn detail_columns(&self) -> usize {
        self.detail
            .map_or(1, |r| ((r.size.width - 16) / self.cw).max(1)) as usize
    }
    pub(super) fn detail_rows(&self) -> usize {
        self.detail
            .map_or(1, |r| ((r.size.height - self.row - 12) / self.row).max(1)) as usize
    }
}
fn rect(x: u32, y: u32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x as i32, y as i32), Size::new(w, h))
}
fn parts(r: Rectangle) -> (u32, u32, u32, u32) {
    (
        r.top_left.x as u32,
        r.top_left.y as u32,
        r.size.width,
        r.size.height,
    )
}
fn fill(s: &mut Surface<'_>, r: Rectangle, c: Rgb888) {
    s.rectangle(r.top_left, r.size, c);
}
fn label(s: &mut Surface<'_>, area: Rectangle, text: &str, c: Rgb888, cw: u32) {
    let font = if cw == 10 { &FONT_10X20 } else { &FONT_6X10 };
    // 每个控件使用自己的裁剪目标，长内容不能越过控件或覆盖其他面板。
    let mut target = s.clipped(&area);
    let display = text
        .chars()
        .map(|c| if (' '..='~').contains(&c) { c } else { '?' })
        .collect::<String>();
    let _ = Label::with_baseline(
        &display,
        area.top_left,
        MonoTextStyle::new(font, c),
        embedded_graphics::text::Baseline::Top,
    )
    .draw(&mut target);
}
fn frame(s: &mut Surface<'_>, r: Rectangle, focus: bool) {
    fill(s, r, if focus { style::FOCUS } else { style::BORDER });
    fill(
        s,
        Rectangle::new(r.top_left + Point::new(2, 2), r.size - Size::new(4, 4)),
        style::SURFACE,
    );
}
fn lines(s: &mut Surface<'_>, r: Rectangle, text: &Text, scroll: usize, l: &Layout) {
    for (i, line) in text
        .lines
        .iter()
        .skip(scroll)
        .take((r.size.height / l.row) as usize)
        .enumerate()
    {
        label(
            s,
            Rectangle::new(
                r.top_left + Point::new(0, (i as u32 * l.row) as i32),
                Size::new(r.size.width, l.row),
            ),
            line,
            style::TEXT,
            l.cw,
        );
    }
}
fn editor_line(s: &mut Surface<'_>, r: Rectangle, editor: &Editor, focused: bool, l: &Layout) {
    let cursor = editor.text()[..editor.cursor()].chars().count();
    let width = (r.size.width / l.cw).saturating_sub(3) as usize;
    let start = cursor.saturating_sub(width.saturating_sub(1));
    let display = editor
        .text()
        .chars()
        .skip(start)
        .take(width)
        .collect::<String>();
    fill(s, r, style::BACKGROUND);
    label(s, r, &format!("> {display}"), style::TEXT, l.cw);
    if focused {
        fill(
            s,
            rect(
                r.top_left.x as u32 + (2 + cursor - start) as u32 * l.cw,
                r.top_left.y as u32 + l.row - 3,
                l.cw,
                2,
            ),
            style::FOCUS,
        );
    }
}

fn button(s: &mut Surface<'_>, r: Rectangle, name: &str, focused: bool, l: &Layout) {
    fill(
        s,
        r,
        if focused {
            style::FOCUS
        } else {
            style::BACKGROUND
        },
    );
    label(
        s,
        r,
        name,
        if focused { style::SURFACE } else { style::TEXT },
        l.cw,
    );
}

fn display_path(path: &str, columns: usize) -> String {
    let chars = path.chars().count();
    if chars > columns {
        format!(
            "~{}",
            path.chars()
                .skip(chars - columns.saturating_sub(1))
                .collect::<String>()
        )
    } else {
        String::from(path)
    }
}

fn file_dialog(s: &mut Surface<'_>, r: Rectangle, dialog: &FileDialog, view: &View, l: &Layout) {
    frame(s, r, true);
    let (x, y, w, h) = parts(r);
    let title = match dialog {
        FileDialog::NewDirectory => "New folder",
        FileDialog::Delete(_) => "Delete permanently?",
        FileDialog::Rename(_) => "Rename file",
        FileDialog::Copy(_) => "Copy file",
        FileDialog::OverwriteCopy { .. } => "Replace existing file?",
        FileDialog::DiagnosticExport if l.diagnostic_path.is_some() => "Export diagnostics to",
        FileDialog::DiagnosticExport => "Export diagnostics",
        FileDialog::DiagnosticOverwrite { .. } => "Replace diagnostic export?",
    };
    label(
        s,
        rect(x + 8, y + 6, w - 16, l.row),
        title,
        style::TEXT,
        l.cw,
    );
    let columns = ((w - 16) / l.cw) as usize;
    let mut text = Text::new(columns);
    match dialog {
        FileDialog::NewDirectory => {
            let _ = write!(text, "Enter an absolute or relative path.");
        }
        FileDialog::Delete(reference)
        | FileDialog::Rename(reference)
        | FileDialog::Copy(reference) => {
            let max = columns * if dialog.accepts_path() { 2 } else { 3 };
            let _ = text.write_str(&display_path(reference.path.as_str(), max));
        }
        FileDialog::OverwriteCopy { source, target } => {
            let source = display_path(source.path.as_str(), columns.saturating_sub(5));
            let target = display_path(target.path.as_str(), (columns * 2).saturating_sub(3));
            let _ = write!(text, "From {source}\nTo {target}");
        }
        FileDialog::DiagnosticExport | FileDialog::DiagnosticOverwrite { .. } => {
            if let Some(path) = &l.diagnostic_path {
                let rows = (h - 8) / l.row - 4;
                let _ = text.write_str(&display_path(path.as_str(), columns * rows as usize));
            } else {
                let _ = write!(
                    text,
                    "Absolute path or relative to\n{}",
                    display_path(view.directory.as_str(), columns)
                );
            }
        }
    }
    lines(
        s,
        rect(x + 8, y + l.row + 4, w - 16, h - 8 - l.row * 3),
        &text,
        0,
        l,
    );
    for &(focus, area) in &l.controls {
        let focused = view.focus == focus;
        match focus {
            Focus::DialogInput => editor_line(s, area, &view.path_editor, focused, l),
            Focus::DialogCancel => button(s, area, "Cancel", focused, l),
            Focus::DialogConfirm => button(
                s,
                area,
                match dialog {
                    FileDialog::NewDirectory => "Create",
                    FileDialog::Delete(_) => "Delete",
                    FileDialog::Rename(_) => "Rename",
                    FileDialog::Copy(_) => "Copy",
                    FileDialog::OverwriteCopy { .. } => "Replace",
                    FileDialog::DiagnosticExport => "Export",
                    FileDialog::DiagnosticOverwrite { .. } => "Replace",
                },
                focused,
                l,
            ),
            _ => (),
        }
    }
}
impl View {
    pub fn render(&mut self, s: &mut Surface<'_>) {
        let l = Layout::new(self);
        let w = self.geometry.width();
        let h = self.geometry.height();
        let _ = s.clear(style::BACKGROUND);
        label(
            s,
            rect(12, 8, w - l.cw * 12, l.row),
            "RadishRoot Workbench",
            style::TEXT,
            l.cw,
        );
        let volume = if let Some(v) = self.volume {
            let gpt = if let Some(issue) = v.gpt_primary_issue {
                format!("  GPT degraded: primary {}", issue.name())
            } else if let Some(issue) = v.gpt_backup_issue {
                format!("  GPT degraded: backup {}", issue.name())
            } else {
                String::new()
            };
            format!(
                "/data  {:?}  {}{gpt}  Power: {}",
                v.mount_state,
                if v.mount_state == MountState::Offline
                    || self.copy_progress.is_some()
                    || !matches!(self.power, services::power::State::Running)
                {
                    "WRITES BLOCKED"
                } else if v.read_only {
                    "READ ONLY"
                } else {
                    "WRITABLE"
                },
                self.power.label()
            )
        } else if self.missing_volume_operation.is_some() {
            String::from("/data  UNAVAILABLE  GPT layout unverified")
        } else {
            String::from("Volume: loading")
        };
        label(
            s,
            rect(12, l.row + 12, w - 24, l.row),
            &volume,
            style::MUTED,
            l.cw,
        );
        status::draw(s, self, &l);
        if let Some(f) = l.files {
            frame(
                s,
                f,
                matches!(
                    self.focus,
                    Focus::Files
                        | Focus::Refresh
                        | Focus::NextPage
                        | Focus::FilesUp
                        | Focus::FilesDown
                        | Focus::FilePath
                        | Focus::ParentDirectory
                        | Focus::OpenDirectory
                        | Focus::PreviewFile
                        | Focus::OpenTerminal
                        | Focus::FileDetails
                        | Focus::NewDirectory
                        | Focus::DeleteEntry
                        | Focus::RenameEntry
                        | Focus::CopyEntry
                        | Focus::DiagnosticExport
                ),
            );
            let (x, y, fw, fh) = parts(f);
            let path_bar = rect(x + 8, y + 4, fw - 16, l.row);
            if self.focus == Focus::FilePath {
                editor_line(s, path_bar, &self.path_editor, true, &l);
            } else {
                let state = self.update.label();
                let width = ((fw - 16) / l.cw) as usize;
                let visible = width.saturating_sub(state.len() + "Files  []".len());
                let path = display_path(self.directory.as_str(), visible);
                label(
                    s,
                    path_bar,
                    &format!("Files {path} [{state}]"),
                    if matches!(
                        self.update,
                        UpdateState::Failed(_) | UpdateState::Unstable | UpdateState::ScanLimit
                    ) {
                        style::ERROR
                    } else {
                        style::TEXT
                    },
                    l.cw,
                );
            }
            let body = l
                .controls
                .iter()
                .find(|(f, _)| *f == Focus::Files)
                .unwrap()
                .1;
            match &self.page {
                Err(_) if self.missing_volume_operation.is_some() => {
                    let mut t = Text::new((body.size.width / l.cw) as usize);
                    let _ = write!(t, "DATA unavailable.\nOpen Details for the startup error.");
                    lines(s, body, &t, 0, &l);
                }
                Err(shell::Error::Service(error)) if error.code == Code::NotFound => {
                    let mut t = Text::new((body.size.width / l.cw) as usize);
                    let _ = write!(
                        t,
                        "Directory no longer exists.\nUse Parent or edit the path."
                    );
                    lines(s, body, &t, 0, &l);
                }
                Err(e) => {
                    let mut t = Text::new((body.size.width / l.cw) as usize);
                    let _ = write!(t, "FAILED {e:?}\nUse Refresh to retry.");
                    lines(s, body, &t, 0, &l);
                }
                Ok(_) if self.list_operation.is_none() => {
                    label(s, body, "Loading...", style::MUTED, l.cw)
                }
                Ok(p) if p.entries.is_empty() => {
                    label(s, body, "Empty directory", style::MUTED, l.cw)
                }
                Ok(p) => {
                    let offset = l.file_offset(self);
                    if let Some(bar) = l.file_scrollbar {
                        fill(s, bar.track, style::BORDER);
                        fill(s, bar.thumb(offset), style::FOCUS);
                    }
                    for (i, e) in p
                        .entries
                        .iter()
                        .enumerate()
                        .skip(offset)
                        .take(l.file_rows())
                    {
                        let r = Rectangle::new(
                            body.top_left + Point::new(0, ((i - offset) as u32 * l.row) as i32),
                            Size::new(body.size.width, l.row),
                        );
                        if i == self.file_row {
                            fill(s, r, style::BACKGROUND);
                        }
                        let columns = (r.size.width / l.cw) as usize;
                        let name_width = columns.saturating_sub(15);
                        let mut name = e.name.chars().take(name_width).collect::<String>();
                        if e.name.chars().count() > name_width {
                            name.pop();
                            name.push('~');
                        }
                        let size = e.size_bytes.map_or(String::from("-"), |n| format!("{n}"));
                        label(
                            s,
                            r,
                            &format!(
                                "{name:<name_width$} {} {size}",
                                if e.kind == FileKind::Directory {
                                    "dir"
                                } else {
                                    "file"
                                }
                            ),
                            style::TEXT,
                            l.cw,
                        );
                    }
                }
            }
            let snapshot = self.file_message.as_ref().map_or_else(
                || {
                    format!(
                        "Details gen={}  more={}",
                        self.list_generation,
                        self.page.as_ref().is_ok_and(|p| p.next.is_some())
                    )
                },
                |(_, message)| match message {
                    FileMessage::Created(path) => format!("Created {}", path.as_str()),
                    FileMessage::Exported(path) => format!("Exported {}", path.as_str()),
                    FileMessage::Removed(path) => format!("Removed {}", path.as_str()),
                    FileMessage::Renamed(path) => format!("Renamed to {}", path.as_str()),
                    FileMessage::Copied {
                        target,
                        bytes,
                        overwritten,
                    } => {
                        let verb = if *overwritten { "Replaced" } else { "Copied" };
                        format!("{verb} {bytes} B {}", target.as_str())
                    }
                    FileMessage::Failed(shell::Error::Service(error))
                        if self.missing_volume_operation.is_some() =>
                    {
                        format!("{:?}. Startup details", error.code)
                    }
                    FileMessage::Failed(shell::Error::Service(error)) => {
                        format!("{:?} ({:?})  Details", error.code, error.stage)
                    }
                    FileMessage::Failed(shell::Error::ResourceLimit { .. }) => {
                        String::from("Resource limit. No write.")
                    }
                    FileMessage::Failed(error) => format!("Directory: {error:?}"),
                },
            );
            let file_status = rect(x + 8, y + fh - l.row * 2 - 4, fw - 16, l.row);
            if self.focus == Focus::FileDetails {
                fill(s, file_status, style::FOCUS);
            }
            label(
                s,
                file_status,
                &snapshot,
                if self.focus == Focus::FileDetails {
                    style::SURFACE
                } else if matches!(self.file_message, Some((_, FileMessage::Failed(_)))) {
                    style::ERROR
                } else {
                    style::MUTED
                },
                l.cw,
            );
        }
        if let Some(t) = l.terminal {
            frame(
                s,
                t,
                matches!(
                    self.focus,
                    Focus::Input
                        | Focus::PreviousResult
                        | Focus::NextResult
                        | Focus::OutputUp
                        | Focus::OutputDown
                        | Focus::Details
                        | Focus::Record
                        | Focus::Locate
                ),
            );
            let (x, y, tw, _) = parts(t);
            let title = if let Some(id) = self
                .locate
                .feedback
                .as_ref()
                .and_then(locate::Feedback::query)
            {
                format!(
                    "Query {:032x}:{}",
                    u128::from_be_bytes(id.boot.0),
                    id.sequence
                )
            } else {
                format!(
                    "Terminal {}/{}  evicted={}  {}",
                    if self.results.is_empty() {
                        0
                    } else {
                        self.selected + 1
                    },
                    self.results.len(),
                    self.evicted,
                    self.shell.directory().as_str()
                )
            };
            label(
                s,
                rect(x + 8, y + 4, tw - 16, l.row),
                &title,
                style::TEXT,
                l.cw,
            );
            let mut text = self.output_window(&l, self.output_scroll);
            let last_page = text.last_page_start(l.output_rows());
            if self.output_scroll > last_page {
                self.output_scroll = last_page;
                text = self.output_window(&l, last_page);
            }
            for row in 0..l.output_rows() {
                if text.file_at(self.output_scroll + row) == Some(self.locate.record) {
                    fill(
                        s,
                        Rectangle::new(
                            l.output.top_left + Point::new(0, (row as u32 * l.row) as i32),
                            Size::new(l.output.size.width, l.row),
                        ),
                        style::BACKGROUND,
                    );
                }
            }
            lines(s, l.output, &text, 0, &l);
            editor_line(s, l.input, &self.editor, self.focus == Focus::Input, &l);
            label(
                s,
                Rectangle::new(
                    l.input.top_left + Point::new(0, l.row as i32),
                    Size::new(l.input.size.width, l.row),
                ),
                &text.output_status(self.output_scroll, self.shell.history().evicted()),
                if text.truncated {
                    style::WARNING
                } else {
                    style::MUTED
                },
                l.cw,
            );
        }
        if let Some(d) = l.detail {
            frame(s, d, true);
            let (x, y, dw, dh) = parts(d);
            let text = self.detail_text();
            let title = if self.preview_path.is_none() {
                "Operation details"
            } else if matches!(self.details.as_ref().map(|reply| &reply.result), Some(Ok(shell::Output::Preview(preview))) if preview.truncated)
            {
                "Preview (64 KiB)"
            } else {
                "File preview"
            };
            label(
                s,
                rect(x + 8, y + 4, dw.saturating_sub(l.cw * 27), l.row),
                title,
                style::TEXT,
                l.cw,
            );
            lines(
                s,
                rect(x + 8, y + l.row + 8, dw - 16, dh - l.row - 12),
                &text,
                if self.preview_path.is_some() {
                    0
                } else {
                    self.detail_scroll
                },
                &l,
            );
        }
        for (focus, r) in &l.controls {
            if focus.in_dialog()
                || matches!(
                    focus,
                    Focus::Files | Focus::Input | Focus::FilePath | Focus::FileDetails
                )
            {
                continue;
            }
            let record;
            let name = match focus {
                Focus::Record => {
                    let target = self.locate_target().expect("visible record");
                    record = format!(
                        "{}/{} {}",
                        self.locate.record + 1,
                        target.count,
                        target.name
                    );
                    &record
                }
                Focus::Locate => "Locate",
                Focus::Refresh => "Refresh",
                Focus::NextPage => "Next",
                Focus::ParentDirectory => "Parent",
                Focus::OpenDirectory => "Open",
                Focus::PreviewFile if r.size.width >= l.cw * 8 => "Preview",
                Focus::PreviewFile => "View",
                Focus::OpenTerminal => "To terminal",
                Focus::FilesUp | Focus::OutputUp | Focus::DetailsUp => "Up",
                Focus::FilesDown | Focus::OutputDown | Focus::DetailsDown => "Down",
                Focus::PreviousResult => "Prev",
                Focus::NextResult => "Next",
                Focus::Details => "Details",
                Focus::Panels => "Panels",
                Focus::CloseDetails => "Close",
                Focus::NewDirectory => "New folder",
                Focus::DeleteEntry => "Delete",
                Focus::RenameEntry => "Rename",
                Focus::CopyEntry => "Copy",
                Focus::DiagnosticExport => "Export",
                _ => "",
            };
            button(s, *r, name, *focus == self.focus, &l);
        }
        let update = if let Some(feedback) = &self.locate.feedback {
            feedback.label()
        } else if self.locate.searching() {
            String::from("Locating in the parent directory...")
        } else {
            match self.update {
                UpdateState::Idle => String::from(
                    "Names: ASCII glyphs; '?' preserves original UTF-8. Lists follow service changes.",
                ),
                UpdateState::Refreshing(UpdateReason::MissedEvents) => {
                    String::from("Change events missed. Re-querying the first directory page.")
                }
                UpdateState::Refreshed(UpdateReason::MissedEvents) => {
                    String::from("Change events missed. Directory refreshed from the first page.")
                }
                UpdateState::Failed(UpdateReason::MissedEvents) => String::from(
                    "Change events missed. Directory re-query failed. Use Refresh to retry.",
                ),
                UpdateState::Refreshing(UpdateReason::NewService)
                | UpdateState::Refreshed(UpdateReason::NewService) => String::from(
                    "Service identity changed: directory re-queried; old results keep their original IDs.",
                ),
                UpdateState::Refreshing(_) => String::from(
                    "Refreshing directory in bounded pages. You can continue editing the command.",
                ),
                UpdateState::Refreshed(UpdateReason::Operation(id)) => format!(
                    "List source {:032x}:{}",
                    u128::from_be_bytes(id.boot.0),
                    id.sequence
                ),
                UpdateState::Refreshed(_) => {
                    String::from("Directory re-queried from the shared service.")
                }
                UpdateState::Failed(_) => String::from(
                    "Directory refresh FAILED. Original command result is unchanged; see operation details.",
                ),
                UpdateState::Unstable => String::from(
                    "Directory keeps changing: automatic refresh stopped after 4 restarts. Use Refresh.",
                ),
                UpdateState::ScanLimit => String::from(
                    "Directory scan limit reached: target not located. Use Refresh; no entry was invented.",
                ),
            }
        };
        label(
            s,
            rect(12, h - l.row - 4, w - 24, l.row),
            &update,
            if self.locate.feedback.is_some() {
                style::WARNING
            } else {
                style::MUTED
            },
            l.cw,
        );
        if let (Some(area), Some(dialog)) = (l.dialog, &self.dialog) {
            file_dialog(s, area, dialog, self, &l);
        }
        for y in 0..12 {
            for x in 0..=y / 2 {
                s.pixel(self.pointer + Point::new(x, y), style::TEXT);
            }
        }
        self.dirty = false;
    }
}
