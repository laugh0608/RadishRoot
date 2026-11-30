//! 唯一文件语义入口。单 BSP 独占后端；真实后端只通过 DATA Partition 访问设备。
pub mod fat;
pub mod path;
pub mod power;
mod types;
use crate::storage::gpt;
use alloc::{collections::VecDeque, string::String, vec::Vec};
use path::Path;
use power::request_power;
pub use types::*;

pub const PAGE_SIZE: usize = 200;
pub const MAX_BYTES: usize = 64 * 1024;
pub const MAX_ENTRIES: u32 = 4096;
const RECORDS: usize = 256;
const RECORD_PATH_BYTES: usize = 128 * 1024;
const EVENTS: usize = 128;
const CHANGES: usize = 32;

pub struct History<T> {
    entries: VecDeque<T>,
    capacity: usize,
    pub evicted: u64,
}
impl<T> History<T> {
    fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity,
            evicted: 0,
        }
    }
    fn push(&mut self, item: T) {
        if self.entries.len() == self.capacity {
            self.entries.pop_front();
            self.evicted = self.evicted.saturating_add(1);
        }
        self.entries.push_back(item);
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &T> {
        self.entries.iter()
    }
}
pub struct Progress {
    pub record: OperationRecord,
    pub mounted: bool,
    transitions: Vec<(Stage, Status)>,
    published: usize,
}
impl Progress {
    pub fn enter(&mut self, stage: Stage, status: Status) {
        self.record.stage = stage;
        self.record.status = status;
        assert!(
            self.transitions.len() < 16,
            "backend exceeded the operation stage bound"
        );
        self.transitions.push((stage, status));
    }
    pub fn completed(&mut self) {
        self.record.last_completed = Some(self.record.stage);
    }
}
pub struct RawEntry {
    pub name: String,
    pub kind: FileKind,
    pub size_bytes: Option<u64>,
}
pub enum Data {
    Synced,
    List {
        entries: Vec<RawEntry>,
        next: Option<u32>,
        matched: Option<usize>,
    },
    Read {
        bytes: Vec<u8>,
        eof: bool,
    },
    Created,
    Removed,
    Renamed,
    Copied,
    Overwritten,
    File,
}
pub enum BackendRequest<'a> {
    Sync,
    List {
        offset: u32,
        target_name: Option<&'a str>,
    },
    Read {
        offset: u64,
        limit: usize,
    },
    CreateText(&'a str),
    OverwriteText(&'a str),
    CreateDirectory,
    Remove,
    Rename {
        source: &'a Path,
    },
    Copy {
        source: &'a Path,
        overwrite: bool,
    },
    LookupFile,
}
pub trait Backend {
    fn volume(&self) -> Result<VolumeInfo, gpt::Error>;
    fn disk(&self) -> Option<DiskInfo> {
        None
    }
    fn run(
        &mut self,
        path: &Path,
        request: BackendRequest<'_>,
        progress: &mut Progress,
    ) -> Result<Data, Cause>;
    fn run_with_checkpoints(
        &mut self,
        path: &Path,
        request: BackendRequest<'_>,
        progress: &mut Progress,
        _checkpoint: &mut dyn FnMut(&mut Progress),
    ) -> Result<Data, Cause> {
        self.run(path, request, progress)
    }
}

struct QueuedCopy {
    progress: Progress,
    overwrite: bool,
}

enum Execution {
    Complete(Data),
    QueueCopy { overwrite: bool },
}

pub struct FileService<B: Backend> {
    backend: Option<B>,
    disk_during_copy: Option<DiskInfo>,
    cooperative_copy: bool,
    queued_copy: Option<QueuedCopy>,
    copying: Option<OperationId>,
    boot: BootId,
    volume: Result<VolumeInfo, gpt::Error>,
    volume_failure: Option<OperationId>,
    generation: u64,
    next_operation: u64,
    next_event: u64,
    pub operations: History<OperationRecord>,
    pub events: History<OperationEvent>,
    pub changes: History<ChangeEvent>,
    power: power::State,
}
impl<B: Backend> FileService<B> {
    pub fn new(backend: B, boot: BootId) -> Result<Self, Code> {
        let volume = backend.volume();
        if boot.0 == [0; 16] || volume.is_ok_and(|v| v.id.0 == [0; 16]) {
            return Err(Code::InvalidArgument);
        }
        let mut operations = History::new(RECORDS);
        operations
            .entries
            .try_reserve_exact(RECORDS)
            .map_err(|_| Code::ResourceLimit)?;
        Ok(Self {
            backend: Some(backend),
            disk_during_copy: None,
            cooperative_copy: false,
            queued_copy: None,
            copying: None,
            boot,
            volume,
            volume_failure: None,
            generation: 0,
            next_operation: 1,
            next_event: 1,
            operations,
            events: History::new(EVENTS),
            changes: History::new(CHANGES),
            power: power::State::Running,
        })
    }
    pub fn boot_id(&self) -> BootId {
        self.boot
    }
    pub fn volume(&self) -> Option<VolumeInfo> {
        self.volume.ok()
    }
    pub fn disk(&self) -> Option<DiskInfo> {
        match &self.backend {
            Some(backend) => backend.disk(),
            None => self.disk_during_copy,
        }
    }
    pub fn enable_cooperative_copy(&mut self) {
        self.cooperative_copy = true;
    }
    pub fn active_copy(&self) -> Option<CopyProgress> {
        let record = self.operation(self.copying?).expect("retained active copy");
        Some(CopyProgress {
            id: record.id,
            stage: record.stage,
            written_bytes: record.partial_effect.written_bytes,
            total_bytes: record.total_bytes,
        })
    }
    pub fn volume_failure(&self) -> Option<OperationId> {
        self.volume_failure
    }
    pub fn operation(&self, id: OperationId) -> Result<&OperationRecord, OperationLookupError> {
        if id.boot != self.boot {
            return Err(OperationLookupError::ForeignBoot);
        }
        if id.sequence == 0 || id.sequence >= self.next_operation {
            return Err(OperationLookupError::Unavailable);
        }
        self.operations
            .iter()
            .find(|record| record.id == id)
            .ok_or(OperationLookupError::Evicted)
    }
    fn take_volume_offline(&mut self, failure: Option<OperationId>) {
        match &mut self.volume {
            Ok(volume) if volume.mount_state != MountState::Offline => {
                volume.mount_state = MountState::Offline;
                self.volume_failure = failure;
            }
            Err(_) if self.volume_failure.is_none() => self.volume_failure = failure,
            _ => {}
        }
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    fn reference(&self, path: Path) -> FileRef {
        FileRef {
            boot: self.boot,
            volume: self.volume.expect("file reference requires a volume").id,
            path,
            generation: self.generation,
        }
    }
    fn current(&self, reference: &FileRef, path: &Path) -> bool {
        reference.boot == self.boot
            && self
                .volume()
                .is_some_and(|volume| reference.volume == volume.id)
            && reference.generation == self.generation
            && reference.path == *path
    }
    fn validate_mutation(&self, volume: VolumeInfo) -> Result<(), Cause> {
        if volume.read_only {
            return Err(Cause::Contract(Code::ReadOnly));
        }
        if !volume.flush_support {
            return Err(Cause::Contract(Code::FlushUnsupported));
        }
        if self.generation == u64::MAX {
            return Err(Cause::Contract(Code::IdentityExhausted));
        }
        Ok(())
    }
    fn validate<'a>(
        &self,
        path: &Path,
        source: Option<&'a Path>,
        request: &'a Request<'a>,
    ) -> Result<BackendRequest<'a>, Cause> {
        let fail = |code| Cause::Contract(code);
        if !matches!(self.power, power::State::Running)
            && (request.mutates() || matches!(request, Request::Power(_)))
        {
            return Err(fail(Code::ShuttingDown));
        }
        let volume = self.volume.map_err(|_| fail(Code::Offline))?;
        if volume.mount_state == MountState::Offline {
            return Err(fail(Code::Offline));
        }
        match request {
            Request::Power(_) => {
                if !volume.flush_support {
                    return Err(fail(Code::FlushUnsupported));
                }
                Ok(BackendRequest::Sync)
            }
            Request::List { cursor, .. } | Request::LocatePage { cursor, .. } => {
                if cursor.is_some_and(|c| !self.current(&c.directory, path)) {
                    return Err(fail(Code::StaleReference));
                }
                let offset = cursor.map_or(0, |c| c.offset);
                if offset >= MAX_ENTRIES {
                    return Err(fail(Code::ResourceLimit));
                }
                let target_name = if let Request::LocatePage { target, .. } = request {
                    if target.boot != self.boot || target.volume != volume.id {
                        return Err(fail(Code::StaleReference));
                    }
                    if target.path.is_root() || target.path.parent() != *path {
                        return Err(fail(Code::InvalidArgument));
                    }
                    target.path.relative().rsplit('/').next()
                } else {
                    None
                };
                Ok(BackendRequest::List {
                    offset,
                    target_name,
                })
            }
            Request::Read {
                offset,
                limit,
                reference,
                ..
            } => {
                if reference.is_some_and(|r| !self.current(r, path)) {
                    return Err(fail(Code::StaleReference));
                }
                if *limit == 0 || *limit > MAX_BYTES || offset.checked_add(*limit as u64).is_none()
                {
                    return Err(fail(Code::InvalidArgument));
                }
                if path.is_root() {
                    return Err(fail(Code::WrongKind));
                }
                Ok(BackendRequest::Read {
                    offset: *offset,
                    limit: *limit,
                })
            }
            Request::CreateText { text, .. } => {
                if path.is_root() {
                    return Err(fail(Code::AlreadyExists));
                }
                if text.len() > MAX_BYTES {
                    return Err(fail(Code::ResourceLimit));
                }
                self.validate_mutation(volume)?;
                Ok(BackendRequest::CreateText(text))
            }
            Request::OverwriteText { text, .. } => {
                if path.is_root() {
                    return Err(fail(Code::WrongKind));
                }
                if text.len() > MAX_BYTES {
                    return Err(fail(Code::ResourceLimit));
                }
                self.validate_mutation(volume)?;
                Ok(BackendRequest::OverwriteText(text))
            }
            Request::LookupFile { .. } => {
                if path.is_root() {
                    return Err(fail(Code::WrongKind));
                }
                Ok(BackendRequest::LookupFile)
            }
            Request::CreateDirectory { .. } => {
                if path.is_root() {
                    return Err(fail(Code::AlreadyExists));
                }
                self.validate_mutation(volume)?;
                Ok(BackendRequest::CreateDirectory)
            }
            Request::Remove { reference, .. } => {
                if path.is_root() {
                    return Err(fail(Code::RootDirectory));
                }
                if reference.is_some_and(|r| !self.current(r, path)) {
                    return Err(fail(Code::StaleReference));
                }
                self.validate_mutation(volume)?;
                Ok(BackendRequest::Remove)
            }
            Request::Rename { reference, .. } => {
                let source = source.expect("rename has source");
                if path.is_root() {
                    return Err(fail(Code::AlreadyExists));
                }
                if source.is_root() {
                    return Err(fail(Code::WrongKind));
                }
                if reference.is_some_and(|r| !self.current(r, source)) {
                    return Err(fail(Code::StaleReference));
                }
                self.validate_mutation(volume)?;
                Ok(BackendRequest::Rename { source })
            }
            Request::Copy {
                reference,
                overwrite,
                ..
            } => {
                let source = source.expect("copy has source");
                if source.is_root() || path.is_root() {
                    return Err(fail(Code::WrongKind));
                }
                if reference.is_some_and(|r| !self.current(r, source))
                    || matches!(overwrite, Overwrite::Confirmed(r) if !self.current(r, path))
                {
                    return Err(fail(Code::StaleReference));
                }
                self.validate_mutation(volume)?;
                Ok(BackendRequest::Copy {
                    source,
                    overwrite: !matches!(overwrite, Overwrite::Deny),
                })
            }
        }
    }
    pub fn execute(&mut self, cwd: &Path, request: Request<'_>) -> Result<Reply, Code> {
        if self.copying.is_some() {
            return Err(Code::Busy);
        }
        // 本后端每请求最多 16 个阶段；预留空间，耗尽时在 IO 前拒绝，不允许回绕。
        if self.next_operation == u64::MAX || self.next_event > u64::MAX - 32 {
            return Err(Code::IdentityExhausted);
        }
        let id = OperationId {
            boot: self.boot,
            sequence: self.next_operation,
        };
        self.next_operation += 1;
        let mut progress = Progress {
            record: OperationRecord {
                id,
                request_kind: request.kind(),
                target: None,
                source: None,
                total_bytes: None,
                stage: Stage::Validate,
                last_completed: None,
                status: Status::Created,
                partial_effect: PartialEffect::default(),
                error: None,
            },
            mounted: false,
            transitions: Vec::new(),
            published: 0,
        };
        progress.enter(Stage::Validate, Status::Created);
        progress.enter(Stage::Validate, Status::Validating);
        let mut power_started = false;
        let result = (|| {
            let path = cwd.resolve(request.path()).map_err(Cause::Path)?;
            progress.record.target = Some(path.clone());
            let source = request
                .source_path()
                .map(|source| cwd.resolve(source))
                .transpose()
                .map_err(Cause::Path)?;
            progress.record.source = source.clone();
            if let Err(error) = self.volume
                && self.volume_failure.is_none()
            {
                progress.completed();
                progress.enter(Stage::Mount, Status::Running);
                return Err(Cause::Gpt(error));
            }
            let action = self.validate(&path, source.as_ref(), &request)?;
            progress.completed();
            if let Request::Power(action) = request {
                self.power = power::State::Preparing(action, id);
                power_started = true;
                // 独占服务且每请求关闭句柄，无异步文件请求可遗留。
                progress.enter(Stage::Drain, Status::Running);
                progress.completed();
            }
            if self.cooperative_copy
                && let BackendRequest::Copy { overwrite, .. } = action
            {
                return Ok(Execution::QueueCopy { overwrite });
            }
            self.backend
                .as_mut()
                .expect("available backend")
                .run(&path, action, &mut progress)
                .map(Execution::Complete)
        })();
        let result = match result {
            Ok(Execution::QueueCopy { overwrite }) => {
                self.publish_stages(&mut progress);
                self.record_operation(progress.record.clone());
                self.copying = Some(id);
                self.queued_copy = Some(QueuedCopy {
                    progress,
                    overwrite,
                });
                return Ok(Reply {
                    operation_id: id,
                    result: Ok(Output::CopyQueued),
                });
            }
            Ok(Execution::Complete(data)) => Ok(data),
            Err(cause) => Err(cause),
        };
        Ok(self.finish(request, progress, result, power_started))
    }

    /// 后端借给唯一挂载。检查点可处理输入和诊断，所有新的磁盘请求在入口拒绝。
    pub fn run_queued_copy(
        &mut self,
        mut yield_to_input: impl FnMut(&mut Self, CopyProgress),
    ) -> Option<Reply> {
        let QueuedCopy {
            mut progress,
            overwrite,
        } = self.queued_copy.take()?;
        let source = progress
            .record
            .source
            .as_ref()
            .expect("queued copy source")
            .clone();
        let target = progress
            .record
            .target
            .as_ref()
            .expect("queued copy target")
            .clone();
        let mut backend = self.backend.take().expect("queued copy has a backend");
        self.disk_during_copy = backend.disk();
        let result = backend.run_with_checkpoints(
            &target,
            BackendRequest::Copy {
                source: &source,
                overwrite,
            },
            &mut progress,
            &mut |progress| {
                self.publish_stages(progress);
                let record = self
                    .operations
                    .entries
                    .back_mut()
                    .expect("retained active copy");
                debug_assert_eq!(Some(record.id), self.copying);
                record.stage = progress.record.stage;
                record.status = progress.record.status;
                record.last_completed = progress.record.last_completed;
                record.total_bytes = progress.record.total_bytes;
                record.partial_effect = progress.record.partial_effect;
                let snapshot = self.active_copy().expect("active checkpoint");
                yield_to_input(self, snapshot);
            },
        );
        self.backend = Some(backend);
        self.disk_during_copy = None;
        let record = self
            .operations
            .entries
            .pop_back()
            .expect("retained active copy");
        debug_assert_eq!(Some(record.id), self.copying);
        self.copying = None;
        let request = Request::Copy {
            source: source.as_str(),
            destination: target.as_str(),
            reference: None,
            overwrite: if overwrite {
                Overwrite::Explicit
            } else {
                Overwrite::Deny
            },
        };
        Some(self.finish(request, progress, result, false))
    }

    fn finish(
        &mut self,
        request: Request<'_>,
        mut progress: Progress,
        result: Result<Data, Cause>,
        power_started: bool,
    ) -> Reply {
        let id = progress.record.id;
        let result = result.and_then(|data| {
            if (request.mutates() || matches!(request, Request::Power(_)))
                && !progress.record.partial_effect.persistence_confirmed
            {
                return Err(Cause::Contract(Code::Io));
            }
            Ok(data)
        });
        if progress.mounted {
            self.volume
                .as_mut()
                .expect("mount requires a volume")
                .mount_state = MountState::Ready;
        }
        let effect = progress.record.partial_effect;
        if request.mutates()
            && (effect.may_have_changed || effect.created || effect.target_truncated)
        {
            self.generation += 1; // 修改请求在 IO 前已拒绝耗尽的代次。
            let path = progress
                .record
                .target
                .as_ref()
                .expect("effect requires a validated path");
            self.changes.push(ChangeEvent {
                volume: self.volume.expect("file changes require a volume").id,
                target: path.clone(),
                parent: path.parent(),
                rename_source: progress
                    .record
                    .source
                    .clone()
                    .filter(|_| request.kind() == RequestKind::Rename),
                request_kind: request.kind(),
                generation: self.generation,
                operation_id: id,
            });
        }
        let result = result.and_then(|data| {
            let path = progress
                .record
                .target
                .as_ref()
                .expect("successful request has path");
            Ok(match data {
                Data::Synced => {
                    let Request::Power(action) = request else {
                        unreachable!("sync request")
                    };
                    if action == power::Action::Sync {
                        Output::Synced
                    } else {
                        Output::PowerPrepared(action)
                    }
                }
                Data::Created => Output::Created(self.reference(path.clone())),
                Data::Removed => Output::Removed(path.clone()),
                Data::Renamed => Output::Renamed {
                    source: progress.record.source.clone().expect("rename has source"),
                    target: self.reference(path.clone()),
                },
                Data::Copied => Output::Copied {
                    source: progress.record.source.clone().expect("copy has source"),
                    target: self.reference(path.clone()),
                    bytes: effect.written_bytes,
                    overwritten: effect.target_truncated,
                },
                Data::Overwritten => Output::Overwritten(self.reference(path.clone())),
                Data::File => Output::File(self.reference(path.clone())),
                Data::Read { bytes, eof } => Output::Read { bytes, eof },
                Data::List {
                    entries,
                    next,
                    matched,
                } => {
                    let offset = match request {
                        Request::List { cursor, .. } | Request::LocatePage { cursor, .. } => {
                            cursor.map_or(0, |c| c.offset)
                        }
                        _ => return Err(Cause::Contract(Code::InvalidArgument)),
                    };
                    if entries.len() > PAGE_SIZE
                        || matched.is_some_and(|i| i >= entries.len())
                        || next.is_some_and(|n| {
                            entries.is_empty() || n != offset + entries.len() as u32
                        })
                    {
                        return Err(Cause::Contract(Code::InvalidArgument));
                    }
                    let resource = |_| Cause::Contract(Code::ResourceLimit);
                    let mut files = Vec::new();
                    files.try_reserve_exact(entries.len()).map_err(resource)?;
                    for e in entries {
                        let child = path.resolve(&e.name).map_err(Cause::Path)?;
                        files.push(FileEntry {
                            reference: self.reference(child),
                            name: e.name,
                            kind: e.kind,
                            size_bytes: e.size_bytes,
                        });
                    }
                    let next = match next {
                        Some(offset) => Some(ListCursor {
                            directory: self.reference(path.try_clone().map_err(resource)?),
                            offset,
                        }),
                        None => None,
                    };
                    let page = ListPage {
                        directory: path.try_clone().map_err(resource)?,
                        entries: files,
                        next,
                    };
                    if matches!(request, Request::LocatePage { .. }) {
                        Output::LocatePage { page, row: matched }
                    } else {
                        Output::List(page)
                    }
                }
            })
        });
        let result = match result {
            Ok(output) => {
                let prepared = matches!(output, Output::PowerPrepared(_));
                if let Output::PowerPrepared(action) = output {
                    self.power = power::State::Prepared(action, id);
                } else if power_started {
                    self.power = power::State::Running;
                }
                progress.enter(
                    if prepared {
                        Stage::PowerReady
                    } else {
                        Stage::Complete
                    },
                    if prepared {
                        Status::Prepared
                    } else {
                        Status::Succeeded
                    },
                );
                progress.completed();
                Ok(output)
            }
            Err(cause) => {
                if power_started {
                    self.power = power::State::Failed(request_power(&request), id);
                }
                let error = SystemError {
                    code: cause.code(),
                    stage: progress.record.stage,
                    last_completed: progress.record.last_completed,
                    object: progress.record.target.clone(),
                    source: progress.record.source.clone(),
                    cause,
                    partial_effect: effect,
                };
                if effect.may_have_changed
                    || matches!(error.code, Code::Io | Code::Corrupt)
                    || matches!(cause, Cause::Stream(_))
                {
                    self.take_volume_offline(Some(id));
                }
                progress.enter(error.stage, Status::Failed);
                progress.record.error = Some(error.clone());
                Err(error)
            }
        };
        self.publish_stages(&mut progress);
        self.record_operation(progress.record);
        Reply {
            operation_id: id,
            result,
        }
    }

    fn publish_stages(&mut self, progress: &mut Progress) {
        for (stage, status) in &progress.transitions[progress.published..] {
            self.events.push(OperationEvent {
                operation_id: progress.record.id,
                seq: self.next_event,
                stage: *stage,
                status: *status,
            });
            self.next_event += 1;
        }
        progress.published = progress.transitions.len();
    }

    fn record_operation(&mut self, record: OperationRecord) {
        // 为后续电源错误的路径保留空间，诊断洪流不能挤掉电源状态机的原记录。
        let pinned = match self.power {
            power::State::Preparing(_, id)
            | power::State::Prepared(_, id)
            | power::State::Stopped(_, id)
            | power::State::Requested(_, id)
            | power::State::Failed(_, id) => Some(id),
            power::State::Running => None,
        };
        let mut path_bytes = self
            .operations
            .iter()
            .map(OperationRecord::path_bytes)
            .sum::<usize>()
            + record.path_bytes();
        while self.operations.entries.len() == self.operations.capacity
            || path_bytes > RECORD_PATH_BYTES - path::PATH_BYTES
        {
            let preserve_front = self
                .operations
                .entries
                .front()
                .is_some_and(|r| Some(r.id) == pinned);
            let removed = self
                .operations
                .entries
                .remove(usize::from(preserve_front))
                .expect("one record and the pinned power record fit the path budget");
            path_bytes -= removed.path_bytes();
            self.operations.evicted = self.operations.evicted.saturating_add(1);
        }
        self.operations.push(record);
    }
}
#[cfg(test)]
pub(crate) mod tests;
