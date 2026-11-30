//! 执行已经完成预检的查询，返回与来源解耦的类型化快照。
use super::{Comparison, Direction, Field, Literal, MAX_COLUMNS, Plan, Source, Transform};
use crate::{
    runtime_contract::MemoryScope,
    services::{self, Backend, FileEntry, FileKind, FileService, OperationId, Request, path::Path},
    shell::{Error, parser::COMMANDS, render, status},
};
use alloc::{borrow::Cow, vec::Vec};
use core::{
    cmp::Ordering,
    fmt::{self, Write},
    mem::size_of,
};

const MAX_ROWS: usize = 1000;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Text(Cow<'static, str>),
    Integer(u64),
    Boolean(bool),
    Null,
}

impl Value {
    fn compare(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => Some(a.cmp(b)),
            (Self::Integer(a), Self::Integer(b)) => Some(a.cmp(b)),
            (Self::Boolean(a), Self::Boolean(b)) => Some(a.cmp(b)),
            (Self::Null, Self::Null) => Some(Ordering::Equal),
            _ => None,
        }
    }

    fn matches(&self, comparison: Comparison, literal: &Literal) -> bool {
        let order = match (self, literal) {
            (Self::Text(a), Literal::Text(b)) => Some(a.as_ref().cmp(b.as_str())),
            (Self::Integer(a), Literal::Integer(b)) => Some(a.cmp(b)),
            (Self::Boolean(a), Literal::Boolean(b)) => Some(a.cmp(b)),
            (Self::Null, Literal::Null) => Some(Ordering::Equal),
            _ => None,
        };
        match comparison {
            Comparison::Equal => order.is_some_and(Ordering::is_eq),
            Comparison::NotEqual => !order.is_some_and(Ordering::is_eq),
            Comparison::Less => order.is_some_and(Ordering::is_lt),
            Comparison::LessEqual => order.is_some_and(Ordering::is_le),
            Comparison::Greater => order.is_some_and(Ordering::is_gt),
            Comparison::GreaterEqual => order.is_some_and(Ordering::is_ge),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionError {
    WorkspaceLimit { stage: usize },
    RowLimit { stage: usize, observed: usize },
    ByteLimit { stage: usize, observed: usize },
}

impl ExecutionError {
    pub(crate) fn detail(self) -> (usize, &'static str, Option<(usize, usize)>) {
        match self {
            Self::WorkspaceLimit { stage } => (stage, "WorkspaceLimit", None),
            Self::RowLimit { stage, observed } => (stage, "RowLimit", Some((MAX_ROWS, observed))),
            Self::ByteLimit { stage, observed } => {
                (stage, "ByteLimit", Some((MAX_BYTES, observed)))
            }
        }
    }
}

pub struct Table {
    columns: Vec<Field>,
    values: Vec<Value>,
    order: Vec<usize>,
    related_operation: Option<OperationId>,
}

impl Table {
    pub fn columns(&self) -> &[Field] {
        &self.columns
    }
    pub(crate) fn related_operation(&self) -> Option<OperationId> {
        self.related_operation
    }

    pub fn rows(&self) -> impl ExactSizeIterator<Item = &[Value]> {
        let width = self.columns.len();
        (0..self.values.len() / width).map(move |position| {
            let start = self.order.get(position).copied().unwrap_or(position) * width;
            &self.values[start..start + width]
        })
    }

    pub(crate) fn allocated_bytes(&self) -> usize {
        self.columns.capacity() * size_of::<Field>()
            + self.values.capacity() * size_of::<Value>()
            + self.order.capacity() * size_of::<usize>()
            + self
                .values
                .iter()
                .map(|value| match value {
                    Value::Text(Cow::Owned(text)) => text.capacity(),
                    _ => 0,
                })
                .sum::<usize>()
    }
}

struct RecordBytes(usize);

impl Write for RecordBytes {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0 = self.0.checked_add(text.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}

struct Collector<'a> {
    schema: &'static [Field],
    stages: &'a [Transform],
    sort: [Option<(usize, Direction)>; MAX_COLUMNS],
    slots: [usize; MAX_COLUMNS],
    width: usize,
    table: Table,
    records_bytes: usize,
}

fn slot(schema: &[Field], field: Field) -> usize {
    schema
        .iter()
        .position(|&f| f == field)
        .expect("bound query field")
}

impl<'a> Collector<'a> {
    fn new(schema: &'static [Field], stages: &'a [Transform], columns: Vec<Field>) -> Self {
        let mut slots = [0; MAX_COLUMNS];
        for (index, &field) in columns.iter().enumerate() {
            slots[index] = slot(schema, field);
        }
        let mut width = columns.len();
        // A later stable sort makes its key primary. Earlier keys only break ties.
        let mut sort = [None; MAX_COLUMNS];
        let mut keys = 0;
        for transform in stages.iter().rev() {
            if let Transform::Sort(field, direction) = *transform {
                let field_slot = slot(schema, field);
                let key = slots[..width]
                    .iter()
                    .position(|&i| i == field_slot)
                    .unwrap_or_else(|| {
                        let key = width;
                        slots[key] = field_slot;
                        width += 1;
                        key
                    });
                if !sort[..keys].iter().flatten().any(|&(i, _)| i == key) {
                    sort[keys] = Some((key, direction));
                    keys += 1;
                }
            }
        }
        Self {
            schema,
            stages,
            sort,
            slots,
            width,
            table: Table {
                columns,
                values: Vec::new(),
                order: Vec::new(),
                related_operation: None,
            },
            records_bytes: 2,
        }
    }

    fn push<const N: usize>(&mut self, mut values: [Value; N]) -> Result<(), ExecutionError> {
        debug_assert_eq!(N, self.schema.len());
        // Filtering preserves relative order. Projection never changes a surviving field's value.
        for transform in self.stages {
            if let Transform::Where(field, comparison, literal) = transform
                && !values[slot(self.schema, *field)].matches(*comparison, literal)
            {
                return Ok(());
            }
        }
        let position = self.table.values.len() / self.width;
        let stage = self.stages.len() + 1;
        if position == MAX_ROWS {
            return Err(ExecutionError::RowLimit {
                stage,
                observed: position + 1,
            });
        }
        let projection = &self.slots[..self.table.columns.len()];
        let mut bytes = RecordBytes(self.records_bytes);
        let measured = (|| {
            if position != 0 {
                bytes.write_char(',')?;
            }
            render::query_row(&mut bytes, projection.iter().map(|&i| &values[i]))
        })();
        measured.map_err(|_| ExecutionError::WorkspaceLimit { stage })?;
        if bytes.0 > MAX_BYTES {
            return Err(ExecutionError::ByteLimit {
                stage,
                observed: bytes.0,
            });
        }
        self.table
            .values
            .try_reserve(self.width)
            .map_err(|_| ExecutionError::WorkspaceLimit { stage: 1 })?;
        for &i in &self.slots[..self.width] {
            self.table
                .values
                .push(core::mem::replace(&mut values[i], Value::Null));
        }
        self.records_bytes = bytes.0;
        Ok(())
    }

    fn finish(mut self) -> Result<Table, ExecutionError> {
        if self.sort[0].is_some() {
            let rows = self.table.values.len() / self.width;
            self.table.order.try_reserve_exact(rows).map_err(|_| {
                let sort = self
                    .stages
                    .iter()
                    .rposition(|step| matches!(step, Transform::Sort(..)));
                ExecutionError::WorkspaceLimit {
                    stage: sort.expect("sort key has a stage") + 2,
                }
            })?;
            self.table.order.extend(0..rows);
            self.table.order.sort_unstable_by(|a, b| {
                for &(i, direction) in self.sort.iter().flatten() {
                    let lhs = &self.table.values[a * self.width + i];
                    let rhs = &self.table.values[b * self.width + i];
                    let order = match (lhs, rhs) {
                        (Value::Null, Value::Null) => Ordering::Equal,
                        (Value::Null, _) => Ordering::Greater,
                        (_, Value::Null) => Ordering::Less,
                        (a, b) => {
                            let order = a.compare(b).expect("same query column type");
                            match direction {
                                Direction::Ascending => order,
                                Direction::Descending => order.reverse(),
                            }
                        }
                    };
                    if !order.is_eq() {
                        return order;
                    }
                }
                a.cmp(b)
            });
            let projected = self.table.columns.len();
            if projected < self.width {
                // Keep row positions for the index while releasing the sort-only values.
                let mut i = 0;
                self.table.values.retain(|_| {
                    let keep = i % self.width < projected;
                    i += 1;
                    keep
                });
            }
        }
        Ok(self.table)
    }
}

pub(in crate::shell) fn execute<B: Backend>(
    plan: Plan,
    cwd: &Path,
    files: &mut FileService<B>,
    operation_id: &mut Option<OperationId>,
    memory_source: Option<status::MemorySource>,
) -> Result<Table, Error> {
    let Plan {
        source,
        stages,
        columns,
    } = plan;
    let mut result = Collector::new(source.kind().schema(), &stages, columns);
    match source {
        Source::Help => {
            for command in &COMMANDS {
                result
                    .push([
                        Value::Text(Cow::Borrowed(command.name)),
                        Value::Boolean(command.modifies),
                        Value::Text(Cow::Borrowed(command.result)),
                        Value::Text(Cow::Borrowed(command.usage)),
                    ])
                    .map_err(Error::QueryExecution)?;
            }
        }
        Source::Files(path) => {
            let mut cursor = None;
            loop {
                let reply = files
                    .execute(
                        cwd,
                        Request::List {
                            path: path.as_str(),
                            cursor: cursor.as_ref(),
                        },
                    )
                    .map_err(Error::ServiceIdentity)?;
                *operation_id = Some(reply.operation_id);
                let services::Output::List(page) = reply.result.map_err(Error::Service)? else {
                    unreachable!("list request output");
                };
                for entry in page.entries {
                    result
                        .push(file_values(entry))
                        .map_err(Error::QueryExecution)?;
                }
                cursor = page.next;
                if cursor.is_none() {
                    break;
                }
            }
        }
        Source::Status(selection) => collect_status(&mut result, selection, files, memory_source)?,
    }
    result.finish().map_err(Error::QueryExecution)
}

fn collect_status<B: Backend>(
    result: &mut Collector<'_>,
    selection: status::Selection,
    files: &FileService<B>,
    memory_source: Option<status::MemorySource>,
) -> Result<(), Error> {
    use status::Selection;
    match selection {
        Selection::System => result.push(status::system_row(files.boot_id())),
        Selection::Memory(requested) => {
            let sample = memory_source.map(|read| read());
            for scope in [MemoryScope::UsableFrames, MemoryScope::Heap] {
                if requested.is_none_or(|selected| selected == scope) {
                    let stats = sample.and_then(|rows| rows.into_iter().find(|r| r.scope == scope));
                    result
                        .push(status::memory_row(scope, stats))
                        .map_err(Error::QueryExecution)?;
                }
            }
            Ok(())
        }
        Selection::Disk(requested) => {
            let disk = files
                .disk()
                .filter(|d| requested.is_none_or(|id| id == d.id));
            if let Some(disk) = disk {
                result.push(status::disk_row(disk))
            } else if let Some(id) = requested {
                return Err(Error::ObjectUnavailable {
                    kind: selection.kind(),
                    id: id.0,
                });
            } else {
                Ok(())
            }
        }
        Selection::Volume(requested) => {
            let volume = files
                .volume()
                .filter(|v| requested.is_none_or(|id| id == v.id));
            if let Some(volume) = volume {
                let failure = files.volume_failure();
                if requested.is_some() {
                    result.table.related_operation = failure;
                }
                result.push(status::volume_row(volume, files.disk(), failure))
            } else if let Some(id) = requested {
                return Err(Error::ObjectUnavailable {
                    kind: selection.kind(),
                    id: id.0,
                });
            } else {
                Ok(())
            }
        }
    }
    .map_err(Error::QueryExecution)
}

fn file_values(entry: FileEntry) -> [Value; 4] {
    let (kind, size) = match entry.kind {
        FileKind::File => ("file", entry.size_bytes.map_or(Value::Null, Value::Integer)),
        FileKind::Directory => ("directory", Value::Null),
    };
    [
        Value::Text(Cow::Owned(entry.name)),
        Value::Text(Cow::Owned(entry.reference.path.into())),
        Value::Text(Cow::Borrowed(kind)),
        size,
    ]
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::shell::query::SourceKind;
    use core::{
        alloc::{GlobalAlloc, Layout},
        cell::Cell,
    };
    use std::alloc::System;

    std::thread_local! {
        static FAIL_NEXT_ALLOCATION: Cell<bool> = const { Cell::new(false) };
    }

    struct TestAllocator;

    // SAFETY: Non-injected allocations and all deallocations use the same System allocator.
    // The injection returns a null pointer only for the test thread's next allocation.
    unsafe impl GlobalAlloc for TestAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if FAIL_NEXT_ALLOCATION
                .try_with(|flag| flag.replace(false))
                .unwrap_or(false)
            {
                return core::ptr::null_mut();
            }
            // SAFETY: The caller supplies the layout required by GlobalAlloc.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: All successful allocations use System with this layout.
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: TestAllocator = TestAllocator;

    #[test]
    fn real_row_and_sort_allocation_failures_release_workspace() {
        let schema = SourceKind::Help.schema();
        let stages = [Transform::Sort(Field::Name, Direction::Ascending)];
        let row = || {
            [
                Value::Text(Cow::Borrowed("help")),
                Value::Boolean(false),
                Value::Null,
                Value::Null,
            ]
        };
        let mut collector = Collector::new(schema, &stages, alloc::vec![Field::Modifies]);
        FAIL_NEXT_ALLOCATION.set(true);
        let failure = collector.push(row());
        assert_eq!(failure, Err(ExecutionError::WorkspaceLimit { stage: 1 }));
        assert!(collector.table.values.is_empty());
        assert_eq!(collector.records_bytes, 2);
        collector.push(row()).unwrap();

        FAIL_NEXT_ALLOCATION.set(true);
        let failure = collector.finish();
        assert!(matches!(
            failure,
            Err(ExecutionError::WorkspaceLimit { stage: 2 })
        ));

        let mut recovered = Collector::new(schema, &stages, alloc::vec![Field::Name]);
        recovered.push(row()).unwrap();
        let table = recovered.finish().unwrap();
        assert_eq!(
            table.rows().next().unwrap(),
            [Value::Text(Cow::Borrowed("help"))]
        );
    }

    #[test]
    fn byte_counter_includes_json_escapes_and_utf8() {
        let expected = r#"["é\"\\\n\t\u0001",0,true,null]"#;
        let values = [
            Value::Text(Cow::Borrowed("é\"\\\n\t\u{1}")),
            Value::Integer(0),
            Value::Boolean(true),
            Value::Null,
        ];
        let mut bytes = RecordBytes(0);
        render::query_row(&mut bytes, values.iter()).unwrap();
        assert_eq!(bytes.0, expected.len());
        let mut output = alloc::string::String::new();
        render::query_row(&mut output, values.iter()).unwrap();
        assert_eq!(output, expected);
    }
}
