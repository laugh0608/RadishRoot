use super::path::{Path, PathError};
use crate::storage::{block, gpt, stream};
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootId(pub [u8; 16]);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeId(pub [u8; 16]);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskId(pub [u8; 16]);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationId {
    pub boot: BootId,
    pub sequence: u64,
}
impl core::fmt::Display for OperationId {
    fn fmt(&self, out: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            out,
            "{:032x}:{}",
            u128::from_be_bytes(self.boot.0),
            self.sequence
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    pub boot: BootId,
    pub volume: VolumeId,
    pub path: Path,
    pub generation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    File,
    Directory,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub reference: FileRef,
    pub name: String,
    pub kind: FileKind,
    pub size_bytes: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountState {
    Unchecked,
    Ready,
    Offline,
}
impl MountState {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unchecked => "unchecked",
            Self::Ready => "ready",
            Self::Offline => "offline",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskInfo {
    pub id: DiskId,
    pub capacity_bytes: Option<u64>,
    pub read_only: bool,
    pub flush_support: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeInfo {
    pub id: VolumeId,
    pub capacity_bytes: u64,
    pub read_only: bool,
    pub flush_support: bool,
    pub mount_state: MountState,
    pub gpt_primary_issue: Option<gpt::Issue>,
    pub gpt_backup_issue: Option<gpt::Issue>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestKind {
    List,
    Read,
    CreateText,
    CreateDirectory,
    Remove,
    Rename,
    Copy,
    OverwriteText,
    LookupFile,
    Sync,
    Reboot,
    Shutdown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Validate,
    Drain,
    Mount,
    List,
    Read,
    Create,
    Remove,
    Rename,
    Copy,
    Truncate,
    CheckTarget,
    Write,
    FileSync,
    VolumeSync,
    Unmount,
    DeviceFlush,
    DeviceStop,
    PowerReady,
    Platform,
    Complete,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Created,
    Validating,
    Running,
    Flushing,
    Prepared,
    Requested,
    Succeeded,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    InvalidPath,
    InvalidArgument,
    StaleReference,
    ReadOnly,
    FlushUnsupported,
    NotFound,
    AlreadyExists,
    SameFile,
    WrongKind,
    RootDirectory,
    DirectoryNotEmpty,
    NoSpace,
    Corrupt,
    Io,
    Offline,
    Busy,
    ResourceLimit,
    IdentityExhausted,
    ShuttingDown,
    PlatformUnsupported,
    PowerNotTaken,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatCause {
    UnexpectedEof,
    WriteZero,
    InvalidInput,
    NotFound,
    AlreadyExists,
    DirectoryNotEmpty,
    Corrupt,
    NoSpace,
    NameLength,
    NameCharacter,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Path(PathError),
    Contract(Code),
    Fat(FatCause),
    Gpt(gpt::Error),
    Stream(stream::Error),
    Block(block::Error),
    Platform(PlatformCause),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformCause {
    Discovery(&'static str),
    Acpi(crate::acpi::Error),
    NotTaken,
}
impl Cause {
    pub fn code(self) -> Code {
        match self {
            Self::Platform(PlatformCause::NotTaken) => Code::PowerNotTaken,
            Self::Platform(_) => Code::PlatformUnsupported,
            Self::Path(_) => Code::InvalidPath,
            Self::Contract(c) => c,
            Self::Fat(FatCause::NotFound) => Code::NotFound,
            Self::Fat(FatCause::AlreadyExists) => Code::AlreadyExists,
            Self::Fat(FatCause::DirectoryNotEmpty) => Code::DirectoryNotEmpty,
            Self::Fat(FatCause::NoSpace) => Code::NoSpace,
            Self::Fat(FatCause::Corrupt) => Code::Corrupt,
            Self::Gpt(gpt::Error::Io(_)) => Code::Io,
            Self::Gpt(_) => Code::Corrupt,
            Self::Fat(FatCause::InvalidInput) => Code::WrongKind,
            Self::Fat(FatCause::NameLength | FatCause::NameCharacter) => Code::InvalidPath,
            Self::Stream(stream::Error {
                cause: stream::Cause::Budget,
                ..
            }) => Code::ResourceLimit,
            Self::Fat(_) | Self::Stream(_) | Self::Block(_) => Code::Io,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartialEffect {
    pub created: bool,
    pub written_bytes: usize,
    pub target_truncated: bool,
    pub may_have_changed: bool,
    pub persistence_confirmed: bool,
    pub target_state: Option<TargetState>,
}
impl PartialEffect {
    pub fn persistence_state(self) -> Option<&'static str> {
        self.target_state.map(|_| {
            if self.persistence_confirmed {
                "confirmed"
            } else {
                "unknown"
            }
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetState {
    Unknown,
    Present,
}
impl TargetState {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Present => "present",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemError {
    pub code: Code,
    pub stage: Stage,
    pub last_completed: Option<Stage>,
    pub object: Option<Path>,
    pub source: Option<Path>,
    pub cause: Cause,
    pub partial_effect: PartialEffect,
}
impl SystemError {
    pub(crate) fn path_bytes(&self) -> usize {
        self.object.as_ref().map_or(0, Path::capacity)
            + self.source.as_ref().map_or(0, Path::capacity)
    }

    fn try_clone(&self) -> Result<Self, alloc::collections::TryReserveError> {
        Ok(Self {
            code: self.code,
            stage: self.stage,
            last_completed: self.last_completed,
            object: self.object.as_ref().map(Path::try_clone).transpose()?,
            source: self.source.as_ref().map(Path::try_clone).transpose()?,
            cause: self.cause,
            partial_effect: self.partial_effect,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationRecord {
    pub id: OperationId,
    pub request_kind: RequestKind,
    pub target: Option<Path>,
    pub source: Option<Path>,
    pub total_bytes: Option<u64>,
    pub stage: Stage,
    pub last_completed: Option<Stage>,
    pub status: Status,
    pub partial_effect: PartialEffect,
    pub error: Option<SystemError>,
}
impl OperationRecord {
    pub(crate) fn copy_progress(&self) -> Option<CopyProgress> {
        (self.request_kind == RequestKind::Copy).then_some(CopyProgress {
            id: self.id,
            status: self.status,
            stage: self.stage,
            written_bytes: self.partial_effect.written_bytes,
            total_bytes: self.total_bytes,
        })
    }

    pub(crate) fn path_bytes(&self) -> usize {
        self.target.as_ref().map_or(0, Path::capacity)
            + self.source.as_ref().map_or(0, Path::capacity)
            + self.error.as_ref().map_or(0, SystemError::path_bytes)
    }

    pub(crate) fn try_clone(&self) -> Result<Self, alloc::collections::TryReserveError> {
        Ok(Self {
            id: self.id,
            request_kind: self.request_kind,
            target: self.target.as_ref().map(Path::try_clone).transpose()?,
            source: self.source.as_ref().map(Path::try_clone).transpose()?,
            total_bytes: self.total_bytes,
            stage: self.stage,
            last_completed: self.last_completed,
            status: self.status,
            partial_effect: self.partial_effect,
            error: self
                .error
                .as_ref()
                .map(SystemError::try_clone)
                .transpose()?,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationLookupError {
    ForeignBoot,
    Unavailable,
    Evicted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationEvent {
    pub operation_id: OperationId,
    pub seq: u64,
    pub stage: Stage,
    pub status: Status,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeEvent {
    pub volume: VolumeId,
    pub target: Path,
    pub parent: Path,
    pub rename_source: Option<Path>,
    pub request_kind: RequestKind,
    pub generation: u64,
    pub operation_id: OperationId,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListCursor {
    pub directory: FileRef,
    pub offset: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPage {
    pub directory: Path,
    pub entries: Vec<FileEntry>,
    pub next: Option<ListCursor>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    List(ListPage),
    LocatePage {
        page: ListPage,
        row: Option<usize>,
    },
    Read {
        bytes: Vec<u8>,
        eof: bool,
    },
    Created(FileRef),
    Removed(Path),
    Renamed {
        source: Path,
        target: FileRef,
    },
    Copied {
        source: Path,
        target: FileRef,
        bytes: usize,
        overwritten: bool,
    },
    CopyQueued,
    Overwritten(FileRef),
    File(FileRef),
    Synced,
    PowerPrepared(super::power::Action),
}
pub struct Reply {
    pub operation_id: OperationId,
    pub result: Result<Output, SystemError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyProgress {
    pub id: OperationId,
    pub status: Status,
    pub stage: Stage,
    pub written_bytes: usize,
    pub total_bytes: Option<u64>,
}
#[derive(Clone, Copy)]
pub enum Overwrite<'a> {
    Deny,
    Explicit,
    Confirmed(&'a FileRef),
}
pub enum Request<'a> {
    Power(super::power::Action),
    List {
        path: &'a str,
        cursor: Option<&'a ListCursor>,
    },
    LocatePage {
        path: &'a str,
        target: &'a FileRef,
        cursor: Option<&'a ListCursor>,
    },
    Read {
        path: &'a str,
        offset: u64,
        limit: usize,
        reference: Option<&'a FileRef>,
    },
    CreateText {
        path: &'a str,
        text: &'a str,
    },
    CreateDirectory {
        path: &'a str,
    },
    Remove {
        path: &'a str,
        reference: Option<&'a FileRef>,
    },
    Rename {
        source: &'a str,
        destination: &'a str,
        reference: Option<&'a FileRef>,
    },
    Copy {
        source: &'a str,
        destination: &'a str,
        reference: Option<&'a FileRef>,
        overwrite: Overwrite<'a>,
    },
    OverwriteText {
        path: &'a str,
        text: &'a str,
    },
    LookupFile {
        path: &'a str,
    },
}
impl Request<'_> {
    pub fn path(&self) -> &str {
        match self {
            Self::Power(_) => "/data",
            Self::List { path, .. }
            | Self::LocatePage { path, .. }
            | Self::Read { path, .. }
            | Self::CreateText { path, .. }
            | Self::CreateDirectory { path }
            | Self::OverwriteText { path, .. }
            | Self::LookupFile { path }
            | Self::Remove { path, .. } => path,
            Self::Rename { destination, .. } | Self::Copy { destination, .. } => destination,
        }
    }
    pub(super) fn source_path(&self) -> Option<&str> {
        match self {
            Self::Rename { source, .. } | Self::Copy { source, .. } => Some(source),
            _ => None,
        }
    }
    pub(super) fn mutates(&self) -> bool {
        matches!(
            self,
            Self::CreateText { .. }
                | Self::CreateDirectory { .. }
                | Self::Remove { .. }
                | Self::Rename { .. }
                | Self::Copy { .. }
                | Self::OverwriteText { .. }
        )
    }
    pub fn kind(&self) -> RequestKind {
        match self {
            Self::Power(action) => match action {
                super::power::Action::Sync => RequestKind::Sync,
                super::power::Action::Reboot => RequestKind::Reboot,
                super::power::Action::Shutdown => RequestKind::Shutdown,
            },
            Self::List { .. } | Self::LocatePage { .. } => RequestKind::List,
            Self::Read { .. } => RequestKind::Read,
            Self::CreateText { .. } => RequestKind::CreateText,
            Self::CreateDirectory { .. } => RequestKind::CreateDirectory,
            Self::Remove { .. } => RequestKind::Remove,
            Self::Rename { .. } => RequestKind::Rename,
            Self::Copy { .. } => RequestKind::Copy,
            Self::OverwriteText { .. } => RequestKind::OverwriteText,
            Self::LookupFile { .. } => RequestKind::LookupFile,
        }
    }
}
