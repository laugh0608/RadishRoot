//! 有界显示投影；缺字只改变显示，不改领域字符串或原始字节。
use alloc::{string::String, vec::Vec};
use core::{
    fmt::{self, Write},
    ops::Range,
};
pub const ROWS: usize = 512;
pub const BYTES: usize = 64 * 1024;
pub struct Text {
    pub lines: Vec<String>,
    file_rows: Vec<(Range<usize>, usize)>,
    pub truncated: bool,
    pub missing_glyphs: bool,
    width: usize,
    bytes: usize,
    visible: Range<usize>,
    budget: Range<usize>,
    row: usize,
    column: usize,
}
impl Text {
    pub fn new(width: usize) -> Self {
        Self::bounded_window(width, 0, ROWS)
    }
    // 终端限额从第 0 行计量，滚动只改变哪些行实际分配字符串。
    pub(super) fn bounded_window(width: usize, skip: usize, rows: usize) -> Self {
        Self::project(width, skip..skip.saturating_add(rows.max(1)), 0..ROWS)
    }
    // 文件预览允许翻完整个样本，限额只约束当前窗口。
    pub(super) fn window(width: usize, skip: usize, rows: usize) -> Self {
        let visible = skip..skip.saturating_add(rows.max(1));
        Self::project(width, visible.clone(), visible)
    }
    fn project(width: usize, visible: Range<usize>, budget: Range<usize>) -> Self {
        Self {
            file_rows: Vec::new(),
            lines: if visible.contains(&0) {
                alloc::vec![String::new()]
            } else {
                Vec::new()
            },
            truncated: false,
            missing_glyphs: false,
            width: width.max(1),
            bytes: 0,
            visible,
            budget,
            row: 0,
            column: 0,
        }
    }
    pub(super) fn width(&self) -> usize {
        self.width
    }
    pub(super) fn output_status(&self, scroll: usize, evicted: u64) -> String {
        let mut status = String::new();
        if self.truncated {
            if self.bytes >= BYTES {
                let _ = write!(status, "Truncated: {} KiB | ", BYTES / 1024);
            } else {
                let _ = write!(status, "Truncated: {ROWS} rows | ");
            }
        }
        let glyph = if self.missing_glyphs { "?" } else { "ASCII" };
        let _ = write!(status, "out:{scroll} history-drop:{evicted} glyph:{glyph}");
        status
    }
    pub(super) fn last_row(&self) -> usize {
        self.row
    }
    pub(super) fn mark_file(&mut self, first: usize, record: usize) {
        let start = self.visible.start.max(first);
        let end = self.visible.end.min(self.row + 1);
        if start < end {
            self.file_rows.push((start..end, record));
        }
    }
    pub(super) fn file_at(&self, line: usize) -> Option<usize> {
        self.file_rows
            .iter()
            .find(|(range, _)| range.contains(&line))
            .map(|(_, record)| *record)
    }
    pub(super) fn last_page_start(&self, rows: usize) -> usize {
        self.row.saturating_sub(rows - 1)
    }
    pub(super) fn preview_content(&mut self, content: &str) {
        let mut parts = content.split('\r');
        if let Some(first) = parts.next() {
            let _ = self.write_str(first);
        }
        for part in parts {
            if self.truncated {
                break;
            }
            let _ = self.write_char('\n');
            let _ = self.write_str(part.strip_prefix('\n').unwrap_or(part));
        }
    }
}
impl Write for Text {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            if self.truncated {
                break;
            }
            let c = match c {
                '\n' => '\n',
                ' '..='~' => c,
                '\t' => ' ',
                _ => {
                    self.missing_glyphs = true;
                    '?'
                }
            };
            if c == '\n' || self.column == self.width {
                if self.row + 1 >= self.budget.end || self.bytes >= BYTES {
                    self.truncated = true;
                    break;
                }
                self.row += 1;
                self.column = 0;
                self.bytes += usize::from(self.row > self.budget.start);
                if self.visible.contains(&self.row) {
                    self.lines.push(String::new());
                }
            }
            if c != '\n' {
                self.column += 1;
                if self.row >= self.budget.start {
                    if self.bytes == BYTES {
                        self.truncated = true;
                        break;
                    }
                    self.bytes += 1;
                }
                if self.visible.contains(&self.row) {
                    self.lines.last_mut().expect("visible text row").push(c);
                }
            }
        }
        Ok(())
    }
}
