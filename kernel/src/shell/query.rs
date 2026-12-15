//! T19 的只读查询预检。计划只携带已绑定的字段、类型化字面量及规范化路径。
mod execute;
pub use super::lexer::LexError;
use super::{
    lexer::{self, Segment, Word},
    parser::COMMANDS,
    status,
};
use crate::services::path::{Path, PathError};
use alloc::{string::String, vec::Vec};
use core::str::Chars;
pub(super) use execute::execute;
pub use execute::{ExecutionError, Table, Value};
pub(super) const MAX_COLUMNS: usize = SourceKind::Status(status::Kind::Volume).schema().len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Files,
    Help,
    Status(status::Kind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Path,
    Kind,
    SizeBytes,
    Modifies,
    Result,
    Usage,
    Version,
    BootIdentity,
    Runtime,
    Scope,
    TotalBytes,
    TrackedBytes,
    AllocatedBytes,
    Id,
    DiskIdentity,
    CapacityBytes,
    ReadOnly,
    FlushSupport,
    MountState,
    FailureOperation,
    GptPrimaryIssue,
    GptBackupIssue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarType {
    String,
    U64,
    Bool,
}

impl ScalarType {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::U64 => "u64",
            Self::Bool => "bool",
        }
    }
}

impl SourceKind {
    pub const fn schema(self) -> &'static [Field] {
        use Field::*;
        match self {
            Self::Files => &[Name, Path, Kind, SizeBytes],
            Self::Help => &[Name, Modifies, Result, Usage],
            Self::Status(status::Kind::System) => &[Name, Version, BootIdentity, Runtime],
            Self::Status(status::Kind::Memory) => {
                &[Scope, TotalBytes, TrackedBytes, AllocatedBytes]
            }
            Self::Status(status::Kind::Disk) => {
                &[Id, Scope, CapacityBytes, ReadOnly, FlushSupport, MountState]
            }
            Self::Status(status::Kind::Volume) => &[
                Id,
                DiskIdentity,
                CapacityBytes,
                ReadOnly,
                FlushSupport,
                MountState,
                FailureOperation,
                GptPrimaryIssue,
                GptBackupIssue,
            ],
        }
    }
}
impl Field {
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Path => "path",
            Self::Kind => "kind",
            Self::SizeBytes => "size_bytes",
            Self::Modifies => "modifies",
            Self::Result => "result",
            Self::Usage => "usage",
            Self::Version => "version",
            Self::BootIdentity => "boot_id",
            Self::Runtime => "runtime",
            Self::Scope => "scope",
            Self::TotalBytes => "total_bytes",
            Self::TrackedBytes => "tracked_bytes",
            Self::AllocatedBytes => "allocated_bytes",
            Self::Id => "id",
            Self::DiskIdentity => "disk_id",
            Self::CapacityBytes => "capacity_bytes",
            Self::ReadOnly => "read_only",
            Self::FlushSupport => "flush_support",
            Self::MountState => "mount_state",
            Self::FailureOperation => "failure_operation",
            Self::GptPrimaryIssue => "gpt_primary_issue",
            Self::GptBackupIssue => "gpt_backup_issue",
        }
    }
    pub fn scalar_type(self) -> ScalarType {
        match self {
            Self::SizeBytes
            | Self::TotalBytes
            | Self::TrackedBytes
            | Self::AllocatedBytes
            | Self::CapacityBytes => ScalarType::U64,
            Self::Modifies | Self::ReadOnly | Self::FlushSupport => ScalarType::Bool,
            _ => ScalarType::String,
        }
    }
    pub fn nullable(self) -> bool {
        matches!(
            self,
            Self::SizeBytes
                | Self::TotalBytes
                | Self::TrackedBytes
                | Self::AllocatedBytes
                | Self::DiskIdentity
                | Self::CapacityBytes
                | Self::MountState
                | Self::FailureOperation
                | Self::GptPrimaryIssue
                | Self::GptBackupIssue
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Files(Path),
    Help,
    Status(status::Selection),
}

impl Source {
    pub(super) fn kind(&self) -> SourceKind {
        match self {
            Self::Files(_) => SourceKind::Files,
            Self::Help => SourceKind::Help,
            Self::Status(selection) => SourceKind::Status(selection.kind()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Literal {
    Text(String),
    Integer(u64),
    Boolean(bool),
    Null,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transform {
    Where(Field, Comparison, Literal),
    Select(Vec<Field>),
    Sort(Field, Direction),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub source: Source,
    pub stages: Vec<Transform>,
    pub columns: Vec<Field>,
}

impl Plan {
    pub(super) fn new(source: Source) -> Result<Self, ExecutionError> {
        let schema = source.kind().schema();
        let mut columns = Vec::new();
        columns
            .try_reserve_exact(schema.len())
            .map_err(|_| ExecutionError::WorkspaceLimit { stage: 1 })?;
        columns.extend_from_slice(schema);
        Ok(Self {
            source,
            stages: Vec::new(),
            columns,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryCode {
    EmptyStage,
    UnsupportedSource,
    UnsupportedTransform,
    Arguments,
    Syntax(LexError),
    UnknownField,
    DuplicateField,
    InvalidLiteral,
    TypeMismatch,
    InvalidComparison,
    InvalidDirection,
    WorkspaceLimit,
    InvalidPath(PathError),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryError {
    pub stage: usize,
    pub code: QueryCode,
    pub token: String,
}

impl QueryError {
    fn new(stage: usize, code: QueryCode, token: &str) -> Self {
        Self {
            stage,
            code,
            token: String::from(token),
        }
    }
}

pub(super) fn is_transform(name: &str) -> bool {
    matches!(name, "where" | "select" | "sort")
}

fn words(segment: Segment, stage: usize) -> Result<Vec<Word>, QueryError> {
    if let Some((error, token)) = segment.error {
        let code = if error == LexError::Arguments {
            QueryCode::Arguments
        } else {
            QueryCode::Syntax(error)
        };
        return Err(QueryError { stage, code, token });
    }
    if segment.words.is_empty() {
        return Err(QueryError::new(stage, QueryCode::EmptyStage, ""));
    }
    for (i, word) in segment.words.iter().enumerate() {
        if word.angle && !(stage > 1 && segment.words[0].text == "where" && i == 2) {
            return Err(QueryError::new(
                stage,
                QueryCode::Syntax(LexError::Operator),
                &word.text,
            ));
        }
    }
    Ok(segment.words)
}

pub(super) fn compile(
    first: Segment,
    chars: &mut Chars<'_>,
    cwd: &Path,
) -> Result<Plan, QueryError> {
    let mut more = first.more;
    let args = words(first, 1)?;
    let name = &args[0].text;
    let kind = COMMANDS
        .iter()
        .find(|c| c.name == name)
        .and_then(|c| c.query_source)
        .ok_or_else(|| QueryError::new(1, QueryCode::UnsupportedSource, name))?;
    let source = match (kind, &args[1..]) {
        (SourceKind::Files, []) => Source::Files(cwd.clone()),
        (SourceKind::Files, [word]) if word.text == "--next" => {
            return Err(QueryError::new(1, QueryCode::UnsupportedSource, "--next"));
        }
        (SourceKind::Files, [word]) => Source::Files(
            cwd.resolve(&word.text)
                .map_err(|cause| QueryError::new(1, QueryCode::InvalidPath(cause), &word.text))?,
        ),
        (SourceKind::Help, []) => Source::Help,
        (SourceKind::Status(kind), []) => Source::Status(kind.selection()),
        _ => return Err(QueryError::new(1, QueryCode::Arguments, name)),
    };
    let mut plan =
        Plan::new(source).map_err(|_| QueryError::new(1, QueryCode::WorkspaceLimit, ""))?;
    while more {
        let segment = lexer::segment(chars);
        more = segment.more;
        let stage = plan.stages.len() + 2;
        let mut args = words(segment, stage)?;
        let transform = transform(stage, &mut args, &plan.columns)?;
        plan.stages
            .try_reserve(1)
            .map_err(|_| QueryError::new(stage, QueryCode::WorkspaceLimit, ""))?;
        if let Transform::Select(fields) = &transform {
            plan.columns.clone_from(fields);
        }
        plan.stages.push(transform);
    }
    Ok(plan)
}

fn transform(stage: usize, args: &mut [Word], visible: &[Field]) -> Result<Transform, QueryError> {
    let fail = |code, token: &str| QueryError::new(stage, code, token);
    let field = |name: &str| {
        visible
            .iter()
            .copied()
            .find(|f| f.name() == name)
            .ok_or_else(|| fail(QueryCode::UnknownField, name))
    };
    let (verb, args) = args.split_first_mut().expect("nonempty query stage");
    let name = verb.text.as_str();
    match (name, args) {
        ("where", [key, op, value]) => {
            let key = field(&key.text)?;
            let cmp = match (op.quoted, op.text.as_str()) {
                (false, "==") => Comparison::Equal,
                (false, "!=") => Comparison::NotEqual,
                (false, "<") => Comparison::Less,
                (false, "<=") => Comparison::LessEqual,
                (false, ">") => Comparison::Greater,
                (false, ">=") => Comparison::GreaterEqual,
                _ => return Err(fail(QueryCode::InvalidComparison, &op.text)),
            };
            let literal = literal(value).map_err(|code| fail(code, &value.text))?;
            let ty = match &literal {
                Literal::Text(_) => Some(ScalarType::String),
                Literal::Integer(_) => Some(ScalarType::U64),
                Literal::Boolean(_) => Some(ScalarType::Bool),
                Literal::Null => None,
            };
            if ty.is_some_and(|ty| ty != key.scalar_type()) {
                return Err(fail(QueryCode::TypeMismatch, key.name()));
            }
            if matches!(literal, Literal::Null | Literal::Boolean(_))
                && !matches!(cmp, Comparison::Equal | Comparison::NotEqual)
            {
                return Err(fail(QueryCode::InvalidComparison, &op.text));
            }
            Ok(Transform::Where(key, cmp, literal))
        }
        ("sort", [key, direction @ ..]) if direction.len() <= 1 => {
            let key = field(&key.text)?;
            let direction = match direction.first().map(|w| w.text.as_str()) {
                None | Some("asc") => Direction::Ascending,
                Some("desc") => Direction::Descending,
                Some(other) => return Err(fail(QueryCode::InvalidDirection, other)),
            };
            Ok(Transform::Sort(key, direction))
        }
        ("select", columns) if !columns.is_empty() => {
            let mut fields = Vec::new();
            fields
                .try_reserve_exact(visible.len())
                .map_err(|_| fail(QueryCode::WorkspaceLimit, ""))?;
            for (index, word) in columns.iter().enumerate() {
                let comma = !word.quoted && word.text == ",";
                if index % 2 == 1 {
                    if !comma || index + 1 == columns.len() {
                        return Err(fail(QueryCode::Arguments, &word.text));
                    }
                    continue;
                }
                if comma {
                    return Err(fail(QueryCode::Arguments, ","));
                }
                let column = field(&word.text)?;
                if fields.contains(&column) {
                    return Err(fail(QueryCode::DuplicateField, &word.text));
                }
                fields.push(column);
            }
            Ok(Transform::Select(fields))
        }
        _ if is_transform(name) => Err(fail(QueryCode::Arguments, name)),
        _ => Err(fail(QueryCode::UnsupportedTransform, name)),
    }
}

fn literal(word: &mut Word) -> Result<Literal, QueryCode> {
    if word.quoted {
        return if word.bare {
            Err(QueryCode::InvalidLiteral)
        } else {
            Ok(Literal::Text(core::mem::take(&mut word.text)))
        };
    }
    match word.text.as_str() {
        "true" => Ok(Literal::Boolean(true)),
        "false" => Ok(Literal::Boolean(false)),
        "null" => Ok(Literal::Null),
        number if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) => number
            .parse()
            .map(Literal::Integer)
            .map_err(|_| QueryCode::InvalidLiteral),
        _ => Err(QueryCode::InvalidLiteral),
    }
}
