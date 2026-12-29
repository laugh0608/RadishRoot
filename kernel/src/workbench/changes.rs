//! 当前目录的有界变更订阅与分页刷新；历史结果保持原快照。
use super::*;
const RESTARTS: u8 = 4;
const PAGES: u32 = services::MAX_ENTRIES.div_ceil(services::PAGE_SIZE as u32);
const COPY_PRESENT_BYTES: usize = 32 * 1024;

fn might_alias(path: &Path, directory: &Path) -> bool {
    !path.is_root()
        && !directory.is_root()
        && path.relative().split('/').count() == directory.relative().split('/').count()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateReason {
    Operation(OperationId),
    CheckPathAlias,
    MissedEvents,
    NewService,
    ServiceOffline,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Refreshing(UpdateReason),
    Refreshed(UpdateReason),
    Failed(UpdateReason),
    Unstable,
    ScanLimit,
}
impl UpdateState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Refreshing(UpdateReason::CheckPathAlias) => "checking-path",
            Self::Refreshing(_) => "refreshing",
            Self::Refreshed(_) => "refreshed",
            Self::Failed(_) => "failed",
            Self::Unstable => "unstable",
            Self::ScanLimit => "scan-limit",
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Subscription {
    boot: BootId,
    volume: Option<VolumeId>,
    generation: u64,
    state: Option<MountState>,
}
pub(super) struct Refresh {
    target: Option<Path>,
    cursor: Option<ListCursor>,
    reason: UpdateReason,
    pages: u32,
    restarts: u8,
}
impl View {
    /// 只检查最多 32 条变更事实；返回是否观察到新状态，不执行 IO。
    pub fn observe_changes<B: Backend>(&mut self, files: &FileService<B>) -> bool {
        let copy = files.active_copy();
        let copy_changed = self.copy_progress.map(copy_checkpoint) != copy.map(copy_checkpoint);
        if self.copy_progress.is_some()
            && copy.is_none()
            && matches!(
                self.file_message,
                Some((
                    None,
                    FileMessage::Failed(shell::Error::ServiceIdentity(Code::Busy))
                ))
            )
        {
            self.file_message = None;
        }
        self.copy_progress = copy;
        self.dirty |= copy_changed;
        let power_changed = self.power != files.power();
        if power_changed {
            self.power = files.power();
            self.power_error = match self.power {
                services::power::State::Failed(_, id) => files
                    .operations
                    .iter()
                    .find(|r| r.id == id)
                    .and_then(|r| r.error.clone()),
                _ => None,
            };
            self.dirty = true;
        }
        let volume = files.volume();
        let missing_volume_operation = if volume.is_none() {
            files.volume_failure()
        } else {
            None
        };
        let availability_changed = self.missing_volume_operation != missing_volume_operation;
        self.missing_volume_operation = missing_volume_operation;
        self.dirty |= availability_changed;
        let now = Subscription {
            boot: files.boot_id(),
            volume: volume.map(|v| v.id),
            generation: files.generation(),
            state: volume.map(|v| v.mount_state),
        };
        let Some(old) = self.subscription.replace(now) else {
            return power_changed || copy_changed || availability_changed;
        };
        let identity = old.boot != now.boot || old.volume != now.volume;
        if !identity && old.generation == now.generation && old.state == now.state {
            return power_changed || copy_changed || availability_changed;
        }
        self.volume = volume;
        self.dirty |= identity || old.state != now.state;
        let mut latest = None;
        let mut check_alias = false;
        let mut observed = old.generation;
        let mut gap = false;
        if !identity && old.generation != now.generation {
            for event in files
                .changes
                .iter()
                .filter(|e| e.generation > old.generation)
            {
                if observed.checked_add(1) != Some(event.generation)
                    || Some(event.volume) != now.volume
                    || event.operation_id.boot != now.boot
                {
                    gap = true;
                }
                observed = event.generation;
                let removing = event.request_kind == RequestKind::Remove;
                let source_parent = event.rename_source.as_ref().map(Path::parent);
                if event.parent == self.directory
                    || source_parent.as_ref() == Some(&self.directory)
                    || (removing && event.target == self.directory)
                {
                    latest = Some(event);
                    check_alias = false;
                } else if might_alias(&event.parent, &self.directory)
                    || source_parent
                        .as_ref()
                        .is_some_and(|parent| might_alias(parent, &self.directory))
                    || (removing && might_alias(&event.target, &self.directory))
                {
                    // FAT 长短名和大小写别名可能指向同一目录。未核实归属时只刷新当前快照。
                    check_alias = true;
                }
            }
            gap |= observed != now.generation;
        }
        let reason = if identity {
            Some(UpdateReason::NewService)
        } else if gap {
            Some(UpdateReason::MissedEvents)
        } else if check_alias {
            Some(UpdateReason::CheckPathAlias)
        } else if let Some(event) = latest {
            Some(UpdateReason::Operation(event.operation_id))
        } else if old.state != now.state
            && now.state == Some(MountState::Offline)
            && self.page.is_ok()
        {
            Some(UpdateReason::ServiceOffline)
        } else {
            None
        };
        if reason.is_none() && self.refresh.is_none() {
            return true;
        }
        if !identity && matches!(self.update, UpdateState::Unstable | UpdateState::ScanLimit) {
            return true;
        }
        let previous = self.refresh.take();
        let reason = match previous.as_ref() {
            Some(refresh) if !identity && refresh.reason == UpdateReason::MissedEvents => {
                UpdateReason::MissedEvents
            }
            _ => reason.unwrap_or_else(|| previous.as_ref().expect("active refresh").reason),
        };
        if matches!(
            reason,
            UpdateReason::MissedEvents | UpdateReason::NewService
        ) {
            self.file_message = None;
        }
        if let UpdateReason::Operation(id) = reason
            && self
                .file_message
                .as_ref()
                .is_some_and(|(previous, message)| {
                    *previous != Some(id)
                        && matches!(
                            message,
                            FileMessage::Created(_)
                                | FileMessage::Exported(_)
                                | FileMessage::Removed(_)
                                | FileMessage::Renamed(_)
                                | FileMessage::Copied { .. }
                        )
                })
        {
            self.file_message = None;
        }
        self.change_operation = match reason {
            UpdateReason::Operation(id) => Some(id),
            _ => None,
        };
        self.dirty = true;
        if self.list_generation == now.generation
            && self.page.is_ok()
            && previous.is_none()
            && !identity
            && now.state.is_some_and(|state| state != MountState::Offline)
        {
            self.update = UpdateState::Refreshed(reason);
            return true;
        }
        let restarts = if identity {
            0
        } else {
            previous.as_ref().map_or(0, |r| r.restarts + 1)
        };
        if restarts > RESTARTS {
            self.update = UpdateState::Unstable;
            return true;
        }
        let target = match reason {
            UpdateReason::Operation(_) => match latest {
                Some(e) if e.request_kind != RequestKind::Remove && e.parent == self.directory => {
                    Some(e.target.clone())
                }
                Some(_) => None,
                None => previous.as_ref().and_then(|r| r.target.clone()),
            },
            _ => None,
        };
        self.refresh = Some(Refresh {
            target,
            cursor: None,
            reason,
            pages: 0,
            restarts,
        });
        self.update = UpdateState::Refreshing(reason);
        true
    }
    /// 一轮最多读取一页；命令和详情由父模块先处理，不阻断草稿编辑。
    pub(super) fn refresh_step<B: Backend>(&mut self, files: &mut FileService<B>) {
        let Some(mut job) = self.refresh.take() else {
            return;
        };
        let (operation, page) = navigation::list(files, &self.directory, ".", job.cursor.as_ref());
        job.pages += 1;
        self.install_page(operation, page, files.generation());
        self.update = match &self.page {
            Err(_) => UpdateState::Failed(job.reason),
            Ok(page) => {
                let at = job.target.as_ref().and_then(|target| {
                    page.entries
                        .iter()
                        .position(|e| e.reference.path == *target)
                });
                if let Some(at) = at {
                    self.file_row = at;
                    self.file_scroll =
                        at.saturating_sub(Layout::new(self).file_rows().saturating_sub(1));
                    UpdateState::Refreshed(job.reason)
                } else if job.target.is_some() && page.next.is_some() {
                    if job.pages >= PAGES {
                        UpdateState::ScanLimit
                    } else {
                        job.cursor = page.next.clone();
                        let reason = job.reason;
                        self.refresh = Some(job);
                        UpdateState::Refreshing(reason)
                    }
                } else {
                    UpdateState::Refreshed(job.reason)
                }
            }
        };
        self.volume = files.volume();
        self.dirty = true;
    }
}

fn copy_checkpoint(copy: CopyProgress) -> (OperationId, Status, Stage, Option<u64>, usize) {
    (
        copy.id,
        copy.status,
        copy.stage,
        copy.total_bytes,
        copy.written_bytes / COPY_PRESENT_BYTES,
    )
}
