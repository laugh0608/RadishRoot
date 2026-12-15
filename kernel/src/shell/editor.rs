use super::{LINE_BYTES, history::History};
use crate::services::path::PATH_BYTES;
use alloc::string::String;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Insert(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Submit,
    Cancel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Previous,
    Next,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Capacity,
    Control,
}
pub struct Editor {
    text: String,
    cursor: usize,
    limit: usize,
    selected: Option<usize>,
    draft: String,
    draft_cursor: usize,
}
impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
impl Editor {
    pub fn new() -> Self {
        Self::with_limit(LINE_BYTES)
    }
    pub(crate) fn path() -> Self {
        Self::with_limit(PATH_BYTES)
    }
    fn with_limit(limit: usize) -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            limit,
            selected: None,
            draft: String::new(),
            draft_cursor: 0,
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn recall(&mut self, direction: Recall, history: &History) {
        let index = match (direction, self.selected) {
            (Recall::Previous, None) if !history.is_empty() => {
                core::mem::swap(&mut self.draft, &mut self.text);
                self.draft_cursor = self.cursor;
                history.len() - 1
            }
            (Recall::Previous, Some(index)) => index.saturating_sub(1),
            (Recall::Next, Some(index)) if index + 1 < history.len() => index + 1,
            (Recall::Next, Some(_)) => {
                core::mem::swap(&mut self.text, &mut self.draft);
                self.draft.clear();
                self.cursor = self.draft_cursor;
                self.selected = None;
                return;
            }
            _ => return,
        };
        self.selected = Some(index);
        let (_, line) = history.get(index).expect("retained history index");
        self.text.clear();
        self.text.reserve_exact(line.len());
        self.text.push_str(line);
        self.cursor = line.len();
    }
    fn previous_boundary(&self) -> usize {
        self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn next_boundary(&self) -> usize {
        self.cursor
            + self.text[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }
    pub fn apply(&mut self, edit: Edit) -> Result<Option<String>, Error> {
        match edit {
            Edit::Insert(c) => {
                if c.is_control() {
                    return Err(Error::Control);
                }
                let needed = self.text.len() + c.len_utf8();
                if needed > self.limit {
                    return Err(Error::Capacity);
                }
                // 回看的行可能按非二次幂长度分配，限制下一次增长的实际容量。
                if needed > self.text.capacity() {
                    let capacity = (2 * self.text.capacity()).clamp(8, self.limit).max(needed);
                    self.text.reserve_exact(capacity - self.text.len());
                }
                self.text.insert(self.cursor, c);
                self.cursor += c.len_utf8();
            }
            Edit::Backspace if self.cursor > 0 => {
                let at = self.previous_boundary();
                self.text.drain(at..self.cursor);
                self.cursor = at;
            }
            Edit::Delete if self.cursor < self.text.len() => {
                self.text.drain(self.cursor..self.next_boundary());
            }
            Edit::Left => self.cursor = self.previous_boundary(),
            Edit::Right => self.cursor = self.next_boundary(),
            Edit::Home => self.cursor = 0,
            Edit::End => self.cursor = self.text.len(),
            Edit::Cancel => {
                self.text.clear();
                self.cursor = 0;
                self.selected = None;
                self.draft.clear();
            }
            Edit::Submit => {
                let text = core::mem::take(&mut self.text);
                self.cursor = 0;
                self.selected = None;
                self.draft.clear();
                return Ok((!text.trim().is_empty()).then_some(text));
            }
            _ => (),
        }
        Ok(None)
    }
}
