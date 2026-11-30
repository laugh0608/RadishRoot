//! 每次取一段命令，只有引号外的竖线能结束该段。
use alloc::{string::String, vec::Vec};
use core::str::Chars;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LexError {
    Arguments,
    Quote,
    Escape,
    Control,
    Operator,
}

#[derive(Default)]
pub(super) struct Word {
    pub text: String,
    pub quoted: bool,
    pub bare: bool,
    pub angle: bool,
}

impl Word {
    fn finish(&mut self, segment: &mut Segment) {
        if self.quoted || self.bare {
            segment.push(core::mem::take(self));
        }
    }
}

pub(super) struct Segment {
    pub words: Vec<Word>,
    pub error: Option<(LexError, String)>,
    pub more: bool,
}

impl Segment {
    fn push(&mut self, word: Word) {
        let limit = if self.words.first().is_some_and(|w| w.text == "select") {
            super::query::MAX_COLUMNS * 2
        } else {
            8
        };
        if self.words.len() == limit {
            self.error.get_or_insert((LexError::Arguments, word.text));
        } else {
            self.words.push(word);
        }
    }
}

pub(super) fn segment(chars: &mut Chars<'_>) -> Segment {
    let mut segment = Segment {
        words: Vec::new(),
        error: None,
        more: false,
    };
    let mut word = Word::default();
    let mut quote = None;
    // 即使遇到错误也识别本段末尾，首段错误才能按普通命令或管道分别报告。
    while let Some(c) = chars.next() {
        if c.is_control() && c != '\t' {
            segment
                .error
                .get_or_insert_with(|| (LexError::Control, String::from(c)));
        }
        if c == '\\' && quote != Some('\'') {
            let escaped = match chars.next() {
                Some(c @ ('\\' | '"' | '\'')) => Some(c),
                Some('n') => Some('\n'),
                Some('r') => Some('\r'),
                Some('t') => Some('\t'),
                other => {
                    segment.error.get_or_insert_with(|| {
                        let mut token = String::from("\\");
                        token.extend(other);
                        (LexError::Escape, token)
                    });
                    None
                }
            };
            word.text.extend(escaped);
            word.bare |= quote.is_none();
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.text.push(c);
            }
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
            word.quoted = true;
        } else if c == '|' {
            segment.more = true;
            break;
        } else if matches!(c, ' ' | '\t') {
            word.finish(&mut segment);
        } else if c == ',' && segment.words.first().is_some_and(|w| w.text == "select") {
            word.finish(&mut segment);
            segment.push(Word {
                text: String::from(","),
                bare: true,
                ..Word::default()
            });
        } else {
            if matches!(c, ';' | '&' | '$' | '`') {
                segment
                    .error
                    .get_or_insert_with(|| (LexError::Operator, String::from(c)));
            }
            word.bare = true;
            word.angle |= matches!(c, '<' | '>');
            word.text.push(c);
        }
    }
    if let Some(q) = quote {
        segment
            .error
            .get_or_insert_with(|| (LexError::Quote, String::from(q)));
    }
    word.finish(&mut segment);
    segment
}
