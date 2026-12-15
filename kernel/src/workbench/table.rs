//! 按列投影已有类型记录。原文借用自快照，只格式化当前行的标量。
use super::text::Text;
use crate::{
    services::{FileEntry, ListPage, OperationEvent, OperationRecord, path::Path},
    shell::{
        history::HistoryRows,
        parser::COMMANDS,
        query::{ScalarType, Table, Value},
    },
};
use alloc::{borrow::Cow, format, string::ToString};
use core::fmt::{Debug, Write};

enum Cell<'a> {
    Text(Cow<'a, str>),
    Integer(u64),
    Boolean(bool),
    Null,
}
impl<'a> Cell<'a> {
    fn text(value: &'a str) -> Self {
        Self::Text(Cow::Borrowed(value))
    }
    fn label(value: impl Debug) -> Self {
        Self::Text(Cow::Owned(format!("{value:?}")))
    }
    fn display(self) -> Cow<'a, str> {
        match self {
            Self::Text(s) => s,
            Self::Integer(n) => Cow::Owned(n.to_string()),
            Self::Boolean(true) => Cow::Borrowed("true"),
            Self::Boolean(false) => Cow::Borrowed("false"),
            Self::Null => Cow::Borrowed("-"),
        }
    }
}

// 有上限的列先扩至首选宽度，余宽平分给名称、路径或命令原文等可伸缩列。
fn widths<const N: usize>(columns: &[(&str, Option<usize>); N], width: usize) -> [usize; N] {
    let available = width.saturating_sub((N - 1) * 2);
    let mut widths = columns.map(|(name, _)| name.len());
    let minimum: usize = widths.iter().sum();
    if minimum > available {
        return [(available / N).max(1); N];
    }
    let mut extra = available - minimum;
    let mut flexible = columns.iter().filter(|(_, cap)| cap.is_none()).count();
    for (width, (_, cap)) in widths.iter_mut().zip(columns) {
        if let Some(cap) = cap {
            let add = cap.saturating_sub(*width).min(extra);
            *width += add;
            extra -= add;
        }
    }
    for (width, (_, cap)) in widths.iter_mut().zip(columns) {
        if cap.is_none() {
            let add = extra / flexible;
            *width += add;
            extra -= add;
            flexible -= 1;
        }
    }
    widths
}

fn row<const N: usize>(text: &mut Text, widths: &[usize; N], cells: [Cell; N]) {
    let numeric = cells.each_ref().map(|c| matches!(c, Cell::Integer(_)));
    let values = cells.map(Cell::display);
    let mut rest = values.each_ref().map(|s| s.as_ref());
    loop {
        let last = rest.iter().rposition(|s| !s.is_empty()).unwrap_or(0);
        for i in 0..=last {
            let width = widths[i];
            let end = rest[i]
                .char_indices()
                .nth(width)
                .map_or(rest[i].len(), |(at, _)| at);
            let (part, tail) = rest[i].split_at(end);
            rest[i] = tail;
            if i > 0 {
                let _ = text.write_str("  ");
            }
            if numeric[i] {
                let _ = write!(text, "{part:>width$}");
            } else if i < last {
                let _ = write!(text, "{part:<width$}");
            } else {
                let _ = text.write_str(part);
            }
        }
        if text.truncated || rest.iter().all(|s| s.is_empty()) {
            break;
        }
        let _ = text.write_char('\n');
    }
}

fn header<const N: usize>(text: &mut Text, columns: [(&str, Option<usize>); N]) -> [usize; N] {
    let widths = widths(&columns, text.width());
    row(text, &widths, columns.map(|(name, _)| Cell::text(name)));
    widths
}
fn table<'a, const N: usize>(
    text: &mut Text,
    columns: [(&str, Option<usize>); N],
    rows: impl Iterator<Item = [Cell<'a>; N]>,
) {
    let widths = header(text, columns);
    for cells in rows {
        if text.truncated {
            break;
        }
        let _ = text.write_char('\n');
        row(text, &widths, cells);
    }
}

fn file_row(entry: &FileEntry) -> [Cell<'_>; 4] {
    [
        Cell::text(&entry.name),
        Cell::label(entry.kind),
        entry.size_bytes.map_or(Cell::Null, Cell::Integer),
        Cell::text(entry.reference.path.as_str()),
    ]
}
pub(super) fn files(text: &mut Text, page: &ListPage) {
    let _ = writeln!(
        text,
        "Files: {}  more={}",
        page.entries.len(),
        page.next.is_some()
    );
    let widths = header(
        text,
        [
            ("Name", None),
            ("Kind", Some(9)),
            ("Bytes", Some(10)),
            ("Path", None),
        ],
    );
    for (index, entry) in page.entries.iter().enumerate() {
        let _ = text.write_char('\n');
        if text.truncated {
            break;
        }
        let first = text.last_row();
        row(text, &widths, file_row(entry));
        text.mark_file(first, index);
    }
}
pub(super) fn history(text: &mut Text, rows: &HistoryRows) {
    let _ = writeln!(text, "History (evicted={}):", rows.evicted());
    table(
        text,
        [("ID", Some(10)), ("Command", None)],
        rows.entries()
            .map(|(id, line)| [Cell::Integer(id), Cell::text(line)]),
    );
}
pub(super) fn help(text: &mut Text) {
    table(
        text,
        [
            ("Name", Some(10)),
            ("Modifies", Some(8)),
            ("Result", Some(14)),
            ("Usage", None),
        ],
        COMMANDS.iter().map(|c| {
            [
                Cell::text(c.name),
                Cell::Boolean(c.modifies),
                Cell::text(c.result),
                Cell::text(c.usage),
            ]
        }),
    );
}
pub(super) fn query(text: &mut Text, result: &Table) {
    match result.columns().len() {
        1 => query_columns::<1>(text, result),
        2 => query_columns::<2>(text, result),
        3 => query_columns::<3>(text, result),
        4 => query_columns::<4>(text, result),
        5 => query_columns::<5>(text, result),
        6 => query_columns::<6>(text, result),
        7 => query_columns::<7>(text, result),
        8 => query_columns::<8>(text, result),
        9 => query_columns::<9>(text, result),
        _ => unreachable!("query schema column count"),
    }
}
fn query_columns<const N: usize>(text: &mut Text, result: &Table) {
    let columns = core::array::from_fn::<_, N, _>(|i| {
        let field = result.columns()[i];
        let cap = match field.scalar_type() {
            ScalarType::String => None,
            ScalarType::U64 => Some(20),
            ScalarType::Bool => Some(5),
        };
        (field.name(), cap)
    });
    table(
        text,
        columns,
        result.rows().map(|row| {
            core::array::from_fn(|i| match &row[i] {
                Value::Text(value) => Cell::text(value),
                Value::Integer(value) => Cell::Integer(*value),
                Value::Boolean(value) => Cell::Boolean(*value),
                Value::Null => Cell::Null,
            })
        }),
    );
}
pub(super) fn operations(text: &mut Text, records: &[OperationRecord], evicted: u64) {
    let _ = writeln!(text, "Operations (evicted={evicted}):");
    if let Some(first) = records.first() {
        let _ = writeln!(text, "Boot {:032x}", u128::from_be_bytes(first.id.boot.0));
    }
    table(
        text,
        [
            ("Seq", Some(5)),
            ("Request", Some(12)),
            ("Stage", Some(10)),
            ("Status", Some(9)),
            ("Written", Some(10)),
            ("Target", None),
        ],
        records.iter().map(|r| {
            [
                Cell::Integer(r.id.sequence),
                Cell::label(r.request_kind),
                Cell::label(r.stage),
                Cell::label(r.status),
                Cell::Integer(r.partial_effect.written_bytes as u64),
                r.target
                    .as_ref()
                    .map(Path::as_str)
                    .map_or(Cell::Null, Cell::text),
            ]
        }),
    );
}
pub(super) fn events(text: &mut Text, events: &[OperationEvent]) {
    table(
        text,
        [("Seq", Some(10)), ("Stage", Some(14)), ("Status", None)],
        events.iter().map(|e| {
            [
                Cell::Integer(e.seq),
                Cell::label(e.stage),
                Cell::label(e.status),
            ]
        }),
    );
}
