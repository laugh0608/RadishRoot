//! 只读状态对象与有序结果行。数值从平台计量和文件服务快照取得。
use super::query::Value;
use crate::{
    runtime_contract::{MemoryScope, MemoryStats},
    services::{BootId, DiskId, DiskInfo, OperationId, VolumeId, VolumeInfo},
};
use alloc::{borrow::Cow, format, string::ToString};

pub type MemorySource = fn() -> [MemoryStats; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    System,
    Memory,
    Disk,
    Volume,
}

impl Kind {
    pub fn selection(self) -> Selection {
        match self {
            Self::System => Selection::System,
            Self::Memory => Selection::Memory(None),
            Self::Disk => Selection::Disk(None),
            Self::Volume => Selection::Volume(None),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Memory => "memory",
            Self::Disk => "disk",
            Self::Volume => "volume",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    System,
    Memory(Option<MemoryScope>),
    Disk(Option<DiskId>),
    Volume(Option<VolumeId>),
}

impl Selection {
    pub(super) fn kind(self) -> Kind {
        match self {
            Self::System => Kind::System,
            Self::Memory(_) => Kind::Memory,
            Self::Disk(_) => Kind::Disk,
            Self::Volume(_) => Kind::Volume,
        }
    }
}

fn text(value: &'static str) -> Value {
    Value::Text(Cow::Borrowed(value))
}

fn identity(value: [u8; 16]) -> Value {
    Value::Text(format!("{:032x}", u128::from_be_bytes(value)).into())
}

pub(super) fn system_row(boot: BootId) -> [Value; 4] {
    let runtime = if cfg!(target_os = "none") {
        "kernel"
    } else {
        "host"
    };
    [
        text("RadishRoot"),
        text(env!("CARGO_PKG_VERSION")),
        identity(boot.0),
        text(runtime),
    ]
}

pub(super) fn memory_row(scope: MemoryScope, stats: Option<MemoryStats>) -> [Value; 4] {
    let [total, tracked, allocated] = stats.map_or([Value::Null, Value::Null, Value::Null], |s| {
        [
            Value::Integer(s.total_bytes),
            Value::Integer(s.tracked_bytes),
            Value::Integer(s.allocated_bytes),
        ]
    });
    [text(scope.name()), total, tracked, allocated]
}

pub(super) fn disk_row(info: DiskInfo) -> [Value; 6] {
    [
        identity(info.id.0),
        text("managed-data-disk"),
        info.capacity_bytes.map_or(Value::Null, Value::Integer),
        Value::Boolean(info.read_only),
        Value::Boolean(info.flush_support),
        Value::Null,
    ]
}

pub(super) fn volume_row(
    info: VolumeInfo,
    disk: Option<DiskInfo>,
    failure: Option<OperationId>,
) -> [Value; 9] {
    [
        identity(info.id.0),
        disk.map_or(Value::Null, |d| identity(d.id.0)),
        Value::Integer(info.capacity_bytes),
        Value::Boolean(info.read_only),
        Value::Boolean(info.flush_support),
        text(info.mount_state.name()),
        failure.map_or(Value::Null, |id| Value::Text(id.to_string().into())),
        info.gpt_primary_issue
            .map_or(Value::Null, |issue| text(issue.name())),
        info.gpt_backup_issue
            .map_or(Value::Null, |issue| text(issue.name())),
    ]
}
