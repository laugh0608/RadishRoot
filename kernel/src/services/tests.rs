use super::*;
#[test]
fn paths_are_component_bounded() {
    let root = Path::root();
    assert_eq!(
        root.resolve("/datax/a"),
        Err(path::PathError::OutsideVolume)
    );
    assert_eq!(root.resolve("../x"), Err(path::PathError::OutsideVolume));
    assert_eq!(
        root.resolve("/data/a/../萝卜.txt").unwrap().as_str(),
        "/data/萝卜.txt"
    );
    assert_eq!(root.resolve("folder").unwrap().parent(), root);
    for bad in ["", "a//b", "bad:/../ok", "🦀.txt"] {
        assert!(root.resolve(bad).is_err());
    }
}
use crate::storage::{
    block, gpt,
    stream::{self, State, Stream},
};
use alloc::{collections::BTreeMap, vec};
use gpt_disk_io::gpt_disk_types::Guid;

struct MemoryBackend {
    calls: usize,
    read_only: bool,
    failure: Option<Stage>,
}
impl Backend for MemoryBackend {
    fn volume(&self) -> Result<VolumeInfo, crate::storage::gpt::Error> {
        Ok(VolumeInfo {
            id: VolumeId([2; 16]),
            capacity_bytes: 1_000_000,
            read_only: self.read_only,
            flush_support: true,
            mount_state: MountState::Unchecked,
            gpt_primary_issue: None,
            gpt_backup_issue: None,
        })
    }
    fn run(
        &mut self,
        _: &Path,
        request: BackendRequest<'_>,
        p: &mut Progress,
    ) -> Result<Data, Cause> {
        self.calls += 1;
        p.mounted = true;
        match request {
            BackendRequest::Sync
            | BackendRequest::CreateDirectory
            | BackendRequest::Remove
            | BackendRequest::Rename { .. }
            | BackendRequest::Copy { .. }
            | BackendRequest::OverwriteText(_)
            | BackendRequest::LookupFile => Err(Cause::Contract(Code::InvalidArgument)),
            BackendRequest::List { target_name, .. } => Ok(Data::List {
                entries: vec![RawEntry {
                    name: String::from("one.txt"),
                    kind: FileKind::File,
                    size_bytes: Some(7),
                }],
                next: Some(1),
                matched: (target_name == Some("one.txt")).then_some(0),
            }),
            BackendRequest::Read { .. } => Ok(Data::Read {
                bytes: b"payload".to_vec(),
                eof: true,
            }),
            BackendRequest::CreateText(text) => {
                p.enter(Stage::Create, Status::Running);
                p.record.partial_effect.created = true;
                p.record.partial_effect.may_have_changed = true;
                p.completed();
                p.enter(Stage::Write, Status::Running);
                p.record.partial_effect.written_bytes = text.len();
                p.completed();
                for stage in [
                    Stage::FileSync,
                    Stage::VolumeSync,
                    Stage::Unmount,
                    Stage::DeviceFlush,
                ] {
                    p.enter(stage, Status::Flushing);
                    if self.failure == Some(stage) {
                        return Err(Cause::Contract(Code::Io));
                    }
                    p.completed();
                }
                p.record.partial_effect.persistence_confirmed = true;
                Ok(Data::Created)
            }
        }
    }
}
fn service() -> FileService<MemoryBackend> {
    FileService::new(
        MemoryBackend {
            calls: 0,
            read_only: false,
            failure: None,
        },
        BootId([1; 16]),
    )
    .unwrap()
}

/// Ordered directory input for query tests with exact sizes and a repeatable failed page.
pub(crate) struct QueryDirectory {
    pub entries: Vec<RawEntry>,
    pub fail_at: Option<(&'static str, u32)>,
}

impl Backend for QueryDirectory {
    fn volume(&self) -> Result<VolumeInfo, crate::storage::gpt::Error> {
        Ok(VolumeInfo {
            id: VolumeId([2; 16]),
            capacity_bytes: 1024 * 1024,
            read_only: true,
            flush_support: true,
            mount_state: MountState::Unchecked,
            gpt_primary_issue: None,
            gpt_backup_issue: None,
        })
    }

    fn run(
        &mut self,
        path: &Path,
        request: BackendRequest<'_>,
        p: &mut Progress,
    ) -> Result<Data, Cause> {
        let BackendRequest::List {
            offset,
            target_name: None,
        } = request
        else {
            return Err(Cause::Contract(Code::InvalidArgument));
        };
        p.mounted = true;
        p.enter(Stage::List, Status::Running);
        if self.fail_at == Some((path.as_str(), offset)) {
            return Err(Cause::Contract(Code::NotFound));
        }
        let start = offset as usize;
        let end = (start + PAGE_SIZE).min(self.entries.len());
        let entries = self
            .entries
            .get(start..end)
            .ok_or(Cause::Contract(Code::InvalidArgument))?
            .iter()
            .map(|entry| RawEntry {
                name: entry.name.clone(),
                kind: entry.kind,
                size_bytes: entry.size_bytes,
            })
            .collect();
        p.completed();
        Ok(Data::List {
            entries,
            next: (end < self.entries.len()).then_some(end as u32),
            matched: None,
        })
    }
}

fn create<'a>(path: &'a str, text: &'a str) -> Request<'a> {
    Request::CreateText { path, text }
}
#[test]
fn validation_and_readonly_are_rejected_before_backend_calls() {
    let mut s = service();
    let root = Path::root();
    for request in [
        create("/datax/escape", "x"),
        create("../escape", "x"),
        Request::Read {
            path: "a",
            offset: u64::MAX,
            limit: 1,
            reference: None,
        },
        Request::Read {
            path: "a",
            offset: 0,
            limit: 0,
            reference: None,
        },
    ] {
        assert!(s.execute(&root, request).unwrap().result.is_err());
    }
    s.volume.as_mut().unwrap().read_only = true;
    assert_eq!(
        s.execute(&root, create("valid.txt", "ok"))
            .unwrap()
            .result
            .unwrap_err()
            .code,
        Code::ReadOnly
    );
    assert_eq!(s.backend.as_ref().unwrap().calls, 0);
    assert_eq!(s.generation(), 0);
    assert_eq!(s.changes.iter().count(), 0);
}
#[test]
fn references_and_pagination_bind_boot_volume_path_and_generation() {
    let mut s = service();
    let root = Path::root();
    let Output::List(page) = s
        .execute(
            &root,
            Request::List {
                path: ".",
                cursor: None,
            },
        )
        .unwrap()
        .result
        .unwrap()
    else {
        panic!()
    };
    let r = page.entries[0].reference.clone();
    for changed in [
        FileRef {
            boot: BootId([3; 16]),
            ..r.clone()
        },
        FileRef {
            volume: VolumeId([4; 16]),
            ..r.clone()
        },
        FileRef {
            generation: 8,
            ..r.clone()
        },
    ] {
        assert_eq!(
            s.execute(
                &root,
                Request::Read {
                    path: "one.txt",
                    offset: 0,
                    limit: 8,
                    reference: Some(&changed)
                }
            )
            .unwrap()
            .result
            .unwrap_err()
            .code,
            Code::StaleReference
        );
    }
    let reply = s.execute(&root, create("new.txt", "abc")).unwrap();
    assert!(reply.result.is_ok());
    assert_eq!(s.generation(), 1);
    let e = s.changes.iter().last().unwrap();
    assert_eq!(e.operation_id, reply.operation_id);
    assert_eq!(e.parent, root);
    assert_eq!(
        s.execute(
            &root,
            Request::List {
                path: ".",
                cursor: page.next.as_ref()
            }
        )
        .unwrap()
        .result
        .unwrap_err()
        .code,
        Code::StaleReference
    );
    assert_eq!(
        s.execute(
            &root,
            Request::Read {
                path: "one.txt",
                offset: 0,
                limit: 8,
                reference: Some(&r)
            }
        )
        .unwrap()
        .result
        .unwrap_err()
        .code,
        Code::StaleReference
    );
    assert_eq!(s.backend.as_ref().unwrap().calls, 2);
}
#[test]
fn every_sync_failure_retains_progress_and_never_publishes_success() {
    for stage in [
        Stage::FileSync,
        Stage::VolumeSync,
        Stage::Unmount,
        Stage::DeviceFlush,
    ] {
        let mut s = service();
        s.backend.as_mut().unwrap().failure = Some(stage);
        let reply = s
            .execute(&Path::root(), create("partial.txt", "abc"))
            .unwrap();
        let e = reply.result.unwrap_err();
        assert_eq!(e.stage, stage);
        assert_eq!(e.partial_effect.written_bytes, 3);
        assert!(e.partial_effect.created);
        assert!(!e.partial_effect.persistence_confirmed);
        assert_eq!(s.volume().unwrap().mount_state, MountState::Offline);
        assert_eq!(s.changes.iter().count(), 1);
        assert!(!s.events.iter().any(|e| e.status == Status::Succeeded));
        assert_eq!(s.operations.iter().last().unwrap().error.as_ref(), Some(&e));
        assert_eq!(
            s.execute(&Path::root(), create("later.txt", "x"))
                .unwrap()
                .result
                .unwrap_err()
                .code,
            Code::Offline
        );
        assert_eq!(s.backend.as_ref().unwrap().calls, 1);
    }
}
#[test]
fn histories_report_eviction_and_ids_never_wrap() {
    let mut s = service();
    for _ in 0..256 {
        assert!(
            s.execute(
                &Path::root(),
                Request::List {
                    path: ".",
                    cursor: None
                }
            )
            .unwrap()
            .result
            .is_ok()
        );
    }
    let first = OperationId {
        boot: s.boot_id(),
        sequence: 1,
    };
    assert_eq!(s.operations.iter().len(), 256);
    assert_eq!(s.operations.evicted, 0);
    assert!(s.operation(first).is_ok());
    let last = s
        .execute(
            &Path::root(),
            Request::List {
                path: ".",
                cursor: None,
            },
        )
        .unwrap();
    assert_eq!(last.operation_id.sequence, 257);
    assert_eq!(s.operations.iter().len(), 256);
    assert_eq!(s.operations.evicted, 1);
    assert_eq!(s.operations.iter().next().unwrap().id.sequence, 2);
    assert_eq!(s.operation(first), Err(OperationLookupError::Evicted));
    assert_eq!(
        s.operation(OperationId {
            sequence: 258,
            ..first
        }),
        Err(OperationLookupError::Unavailable)
    );
    assert_eq!(
        s.operation(OperationId {
            boot: BootId([2; 16]),
            ..first
        }),
        Err(OperationLookupError::ForeignBoot)
    );
    assert!(s.events.evicted > 0);
    let ids: Vec<_> = s.events.iter().map(|e| e.seq).collect();
    assert!(ids.windows(2).all(|w| w[0] + 1 == w[1]));
    let calls = s.backend.as_ref().unwrap().calls;
    s.next_operation = u64::MAX;
    assert!(matches!(
        s.execute(&Path::root(), create("x", "")),
        Err(Code::IdentityExhausted)
    ));
    assert_eq!(s.backend.as_ref().unwrap().calls, calls);
    s.next_operation = 1;
    s.next_event = u64::MAX;
    assert!(matches!(
        s.execute(&Path::root(), create("x", "")),
        Err(Code::IdentityExhausted)
    ));
    assert_eq!(s.backend.as_ref().unwrap().calls, calls);
    s.next_event = 1;
    s.generation = u64::MAX;
    assert_eq!(
        s.execute(&Path::root(), create("x", ""))
            .unwrap()
            .result
            .unwrap_err()
            .code,
        Code::IdentityExhausted
    );
    assert_eq!(s.backend.as_ref().unwrap().calls, calls);
}

#[test]
fn long_path_failures_evict_complete_records_within_the_byte_budget() {
    let mut files = service();
    let root = Path::root();
    let prefix = ("a".repeat(250) + "/").repeat(4);
    let mut first = None;
    for at in 0..256 {
        let path = alloc::format!("{prefix}{at}");
        let reply = files
            .execute(
                &root,
                Request::Copy {
                    source: &path,
                    destination: &path,
                    reference: None,
                    overwrite: Overwrite::Deny,
                },
            )
            .unwrap();
        first.get_or_insert(reply.operation_id);
    }
    assert!(files.operations.iter().len() < 256);
    assert_eq!(
        files.operations.evicted + files.operations.iter().len() as u64,
        256
    );
    assert_eq!(
        files.operation(first.unwrap()),
        Err(OperationLookupError::Evicted)
    );
    assert!(
        files
            .operations
            .iter()
            .map(OperationRecord::path_bytes)
            .sum::<usize>()
            <= RECORD_PATH_BYTES
    );
    let last = files.operations.iter().last().unwrap();
    assert_eq!(
        last.target.as_ref().unwrap().as_str(),
        alloc::format!("/data/{prefix}255")
    );
    assert_eq!(last.source, last.target);
}

pub(crate) struct Disk {
    sectors: BTreeMap<u64, [u8; 512]>,
    reads: usize,
    writes: usize,
    flushes: usize,
}
impl block::BlockDevice for Disk {
    fn info(&self) -> block::Info {
        block::Info {
            sectors: 80_000,
            readonly: false,
            flush: true,
        }
    }
    fn read_blocks(&mut self, lba: u64, b: &mut [u8]) -> Result<(), block::Error> {
        block::validate(self.info(), lba, b.len(), false)?;
        self.reads += b.len() / 512;
        for (i, c) in b.chunks_mut(512).enumerate() {
            c.copy_from_slice(self.sectors.get(&(lba + i as u64)).unwrap_or(&[0; 512]));
        }
        Ok(())
    }
    fn write_blocks(&mut self, lba: u64, b: &[u8]) -> Result<(), block::Error> {
        block::validate(self.info(), lba, b.len(), true)?;
        for (i, c) in b.chunks(512).enumerate() {
            assert!((100..79_000).contains(&(lba + i as u64)));
            self.sectors.insert(lba + i as u64, c.try_into().unwrap());
            self.writes += 1;
        }
        Ok(())
    }
    fn flush(&mut self) -> Result<(), block::Error> {
        self.flushes += 1;
        Ok(())
    }
}
pub(crate) fn formatted() -> (Disk, gpt::Layout) {
    let guid = Guid::parse_or_panic("19e3b3b5-20ad-4d64-8ec4-e97b578589a0");
    let layout = gpt::Layout {
        data_start: 100,
        data_sectors: 78_900,
        esp_start: 40,
        esp_sectors: 60,
        data_readonly: false,
        primary_issue: None,
        backup_issue: None,
        disk_guid: guid,
        data_guid: guid,
    };
    let mut d = Disk {
        sectors: BTreeMap::new(),
        reads: 0,
        writes: 0,
        flushes: 0,
    };
    let state = State::default();
    let mut stream = Stream::new(block::Partition::open(&mut d, &layout).unwrap(), &state);
    fatfs::format_volume(
        &mut &mut stream,
        fatfs::FormatVolumeOptions::new()
            .fat_type(fatfs::FatType::Fat32)
            .bytes_per_cluster(512),
    )
    .unwrap();
    (d, layout)
}

#[test]
fn invalid_gpt_retains_first_mount_error_without_sending_data_requests() {
    let (mut disk, _) = formatted();
    let before = (disk.reads, disk.writes, disk.flushes);
    let gpt = gpt::Error::Invalid {
        primary: gpt::Issue::HeaderCrc,
        backup: gpt::Issue::HeaderCrc,
    };
    let mut files = FileService::new(
        fat::FatBackend::from_gpt(&mut disk, Err(gpt)),
        BootId([1; 16]),
    )
    .unwrap();
    let root = Path::root();
    let list = || Request::List {
        path: "/data",
        cursor: None,
    };
    let first = files.execute(&root, list()).unwrap();
    assert_eq!(files.volume(), None);
    assert_eq!(files.disk(), None);
    assert_eq!(files.volume_failure(), Some(first.operation_id));
    let error = first.result.unwrap_err();
    assert_eq!(error.code, Code::Corrupt);
    assert_eq!(error.stage, Stage::Mount);
    assert_eq!(error.last_completed, Some(Stage::Validate));
    assert_eq!(error.cause, Cause::Gpt(gpt));
    assert_eq!(error.partial_effect, PartialEffect::default());
    for request in [list(), Request::Power(power::Action::Shutdown)] {
        let error = files.execute(&root, request).unwrap().result.unwrap_err();
        assert_eq!(error.code, Code::Offline);
        assert_eq!(error.stage, Stage::Validate);
    }
    assert_eq!(
        files.operation(first.operation_id).unwrap().error.as_ref(),
        Some(&error)
    );
    assert_eq!(files.generation(), 0);
    assert_eq!(files.power(), power::State::Running);
    assert_eq!((disk.reads, disk.writes, disk.flushes), before);
}

pub(crate) fn with_directories(paths: &[&str]) -> (Disk, gpt::Layout) {
    let (mut disk, layout) = formatted();
    let state = State::default();
    let mut stream = Stream::new(block::Partition::open(&mut disk, &layout).unwrap(), &state);
    let fs = fatfs::FileSystem::new(&mut stream, fatfs::FsOptions::new()).unwrap();
    for path in paths {
        fs.root_dir().create_dir(path).unwrap();
    }
    fs.unmount().unwrap();
    state.check().unwrap();
    (disk, layout)
}

pub(crate) fn seed_files(disk: &mut Disk, layout: &gpt::Layout, files: &[(&str, &[u8])]) {
    use fatfs::Write;

    let state = State::default();
    let mut stream = Stream::new(block::Partition::open(disk, layout).unwrap(), &state);
    let fs = fatfs::FileSystem::new(&mut stream, fatfs::FsOptions::new()).unwrap();
    for (path, bytes) in files {
        fs.root_dir()
            .create_file(path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }
    fs.unmount().unwrap();
    state.check().unwrap();
}

#[test]
fn copy_overwrite_checks_file_identity_before_writes_and_keeps_binary_bytes() {
    let (mut disk, layout) = with_directories(&["from", "to"]);
    let expected: Vec<u8> = (0..9001).map(|n| ((n * 17 + 91) % 256) as u8).collect();
    let old = vec![0xdf; 12000];
    seed_files(
        &mut disk,
        &layout,
        &[
            ("from/Long File Name.bin", &expected),
            ("to/target.bin", &old),
            ("empty.bin", b""),
        ],
    );
    let writes_before = disk.writes;
    let root = Path::root();
    let copy = |source, destination, overwrite| Request::Copy {
        source,
        destination,
        reference: None,
        overwrite,
    };
    {
        let mut files =
            FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
        for (dst, mode, code, stage) in [
            (
                "to/target.bin",
                Overwrite::Deny,
                Code::AlreadyExists,
                Stage::Create,
            ),
            (
                "from/Long File Name.bin",
                Overwrite::Explicit,
                Code::SameFile,
                Stage::CheckTarget,
            ),
            (
                "FROM/long file name.bin",
                Overwrite::Explicit,
                Code::SameFile,
                Stage::CheckTarget,
            ),
            (
                "FROM/LONGFI~1.BIN",
                Overwrite::Explicit,
                Code::SameFile,
                Stage::CheckTarget,
            ),
            (
                "to",
                Overwrite::Explicit,
                Code::WrongKind,
                Stage::CheckTarget,
            ),
            (
                "missing.bin",
                Overwrite::Explicit,
                Code::NotFound,
                Stage::CheckTarget,
            ),
        ] {
            let error = files
                .execute(&root, copy("from/Long File Name.bin", dst, mode))
                .unwrap()
                .result
                .unwrap_err();
            assert_eq!(
                (error.code, error.stage, error.partial_effect),
                (code, stage, PartialEffect::default()),
                "{dst}"
            );
        }
        assert_eq!(files.generation(), 0);
        assert_eq!(files.volume().unwrap().mount_state, MountState::Ready);
    }
    assert_eq!(disk.writes, writes_before);

    let mut files =
        FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([2; 16])).unwrap();
    for (src, dst, mode, length, overwrote) in [
        (
            "from/Long File Name.bin",
            "to/new.bin",
            Overwrite::Deny,
            expected.len(),
            false,
        ),
        (
            "from/Long File Name.bin",
            "to/target.bin",
            Overwrite::Explicit,
            expected.len(),
            true,
        ),
        ("empty.bin", "to/empty.bin", Overwrite::Deny, 0, false),
    ] {
        let reply = files.execute(&root, copy(src, dst, mode)).unwrap();
        assert!(
            matches!(reply.result, Ok(Output::Copied {bytes, overwritten, target, ..})
            if bytes == length && overwritten == overwrote && target.path == root.resolve(dst).unwrap())
        );
        let record = files.operations.iter().last().unwrap();
        assert_eq!(record.total_bytes, Some(length as u64));
        assert!(record.partial_effect.persistence_confirmed);
        let change = files.changes.iter().last().unwrap();
        assert!(change.rename_source.is_none());
        assert_eq!(change.target, root.resolve(dst).unwrap());
    }
    for (path, expected) in [
        ("from/Long File Name.bin", expected.as_slice()),
        ("to/new.bin", &expected),
        ("to/target.bin", &expected),
        ("to/empty.bin", b""),
    ] {
        let reply = files
            .execute(
                &root,
                Request::Read {
                    path,
                    offset: 0,
                    limit: 15000,
                    reference: None,
                },
            )
            .unwrap();
        assert!(
            matches!(reply.result, Ok(Output::Read{bytes,eof:true}) if bytes == expected),
            "{path}"
        );
    }
}

#[test]
fn queued_copy_diagnostics_share_the_terminal_record_without_reentering_fat() {
    for interrupt in [false, true] {
        let (mut disk, layout) = formatted();
        let bytes = vec![0x51; 8193];
        seed_files(
            &mut disk,
            &layout,
            &[("source.bin", &bytes), ("target.bin", b"old")],
        );
        let mut backend = fat::FatBackend::new(&mut disk, layout);
        if interrupt {
            backend.inject(Stage::Copy);
        }
        let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
        files.enable_cooperative_copy();
        let mut shell = crate::shell::Shell::new();
        let queued = shell
            .execute("cp --overwrite source.bin target.bin", &mut files)
            .unwrap();
        assert!(matches!(
            queued.result,
            Ok(crate::shell::Output::CopyQueued)
        ));
        let id = queued.operation_id.unwrap();
        assert_eq!(id.sequence, 1);
        let mut phases = Vec::new();
        let finished = files.run_queued_copy(|files, current| {
            assert_eq!(current.id, id);
            assert_eq!(current.total_bytes, Some(8193));
            phases.push((current.stage, current.written_bytes));
            let lookup = shell.execute(&alloc::format!("inspect operation {id}"), files).unwrap();
            assert!(matches!(lookup.result, Ok(crate::shell::Output::Explanation { record, events, .. })
                if record.id == id && record.partial_effect.written_bytes == current.written_bytes
                    && !record.partial_effect.persistence_confirmed && !events.is_empty()));
            assert!(shell.execute("disks", files).unwrap().result.is_ok());
            for line in ["ls", "cp source.bin other.bin", "shutdown"] {
                let rejected = shell.execute(line, files).unwrap();
                assert!(rejected.operation_id.is_none());
                assert!(matches!(rejected.result, Err(crate::shell::Error::ServiceIdentity(Code::Busy))));
            }
            assert_eq!(files.generation(), 0);
            assert_eq!(files.operations.iter().len(), 1);
            assert_eq!(files.changes.iter().len(), 0);
        }).unwrap();
        assert_eq!(finished.operation_id, id);
        assert_eq!(files.changes.iter().next().unwrap().operation_id, id);
        assert_eq!(files.generation(), 1);
        assert_eq!(files.operations.iter().len(), 1);
        assert!(
            files.active_copy().is_none() && files.run_queued_copy(|_, _| unreachable!()).is_none()
        );
        if interrupt {
            assert_eq!(phases, [(Stage::Copy, 0), (Stage::Copy, 4096)]);
            let error = finished.result.unwrap_err();
            assert_eq!(error.last_completed, Some(Stage::Truncate));
            assert_eq!(error.stage, Stage::Copy);
            assert_eq!(error.partial_effect.written_bytes, 4096);
            assert_eq!(
                error.partial_effect.target_state,
                Some(TargetState::Unknown)
            );
            assert_eq!(files.operation(id).unwrap().error, Some(error));
        } else {
            assert_eq!(
                phases,
                [
                    (Stage::Copy, 0),
                    (Stage::Copy, 4096),
                    (Stage::Copy, 8192),
                    (Stage::Copy, 8193),
                    (Stage::FileSync, 8193)
                ]
            );
            assert!(matches!(
                finished.result,
                Ok(Output::Copied {
                    bytes: 8193,
                    overwritten: true,
                    ..
                })
            ));
            assert!(
                files
                    .operation(id)
                    .unwrap()
                    .partial_effect
                    .persistence_confirmed
            );
            let read = shell.execute("cat target.bin 8192", &mut files).unwrap();
            assert_eq!(read.operation_id.unwrap().sequence, 2);
            assert!(
                matches!(read.result, Ok(crate::shell::Output::Bytes { bytes, eof: true, .. }) if bytes == [0x51])
            );
        }
    }
}

#[test]
fn overwrite_copy_failure_preserves_exact_acknowledged_progress_and_stage() {
    let (mut disk, layout) = formatted();
    let input = vec![0x81; 8193];
    seed_files(
        &mut disk,
        &layout,
        &[
            ("source.bin", &input),
            ("target.bin", b"pre-existing bytes"),
        ],
    );
    let mut backend = fat::FatBackend::new(&mut disk, layout);
    backend.inject(Stage::Copy);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let root = Path::root();
    let reply = files
        .execute(
            &root,
            Request::Copy {
                source: "source.bin",
                destination: "target.bin",
                reference: None,
                overwrite: Overwrite::Explicit,
            },
        )
        .unwrap();
    let error = reply.result.unwrap_err();
    assert_eq!((error.code, error.stage), (Code::Io, Stage::Copy));
    assert!(matches!(
        error.cause,
        Cause::Stream(stream::Error {
            phase: stream::Phase::Write,
            cause: stream::Cause::InjectedWrite,
            ..
        })
    ));
    assert_eq!(error.partial_effect.written_bytes, 4096);
    assert_eq!(error.last_completed, Some(Stage::Truncate));
    assert_eq!(
        error.partial_effect.target_state,
        Some(TargetState::Unknown)
    );
    assert_eq!(error.partial_effect.persistence_state(), Some("unknown"));
    assert!(error.partial_effect.target_truncated && error.partial_effect.may_have_changed);
    assert!(!error.partial_effect.created && !error.partial_effect.persistence_confirmed);
    assert_eq!(files.volume().unwrap().mount_state, MountState::Offline);
    let record = files.operations.iter().last().unwrap();
    assert_eq!(record.id, reply.operation_id);
    assert_eq!(record.status, Status::Failed);
    assert_eq!(record.total_bytes, Some(8193));
    assert_eq!(record.error, Some(error));
    let event = files.changes.iter().next().unwrap();
    assert_eq!(event.operation_id, reply.operation_id);
    assert_eq!(event.target.as_str(), "/data/target.bin");
    assert!(event.rename_source.is_none());
}

#[test]
fn overwrite_final_flush_failure_keeps_verified_target_and_unconfirmed_persistence() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("target.txt", b"original")]);
    let mut backend = fat::FatBackend::new(&mut disk, layout);
    backend.inject(Stage::DeviceFlush);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let root = Path::root();
    let reply = files
        .execute(
            &root,
            Request::OverwriteText {
                path: "target.txt",
                text: "new",
            },
        )
        .unwrap();
    let error = reply.result.unwrap_err();
    assert_eq!(
        (error.code, error.stage, error.last_completed),
        (Code::Io, Stage::DeviceFlush, Some(Stage::Unmount))
    );
    let effect = error.partial_effect;
    assert_eq!(effect.written_bytes, 3);
    assert!(effect.target_truncated);
    assert_eq!(effect.target_state, Some(TargetState::Present));
    assert_eq!(effect.persistence_state(), Some("unknown"));
    assert_eq!(
        files.changes.iter().next().unwrap().operation_id,
        reply.operation_id
    );
    let blocked = files
        .execute(&root, create("blocked.txt", "x"))
        .unwrap()
        .result
        .unwrap_err();
    assert_eq!(
        (blocked.code, blocked.stage, blocked.last_completed),
        (Code::Offline, Stage::Validate, None)
    );
    assert_eq!(files.volume_failure(), Some(reply.operation_id));
    let record = files
        .operations
        .iter()
        .find(|record| record.id == reply.operation_id)
        .unwrap();
    assert_eq!(record.partial_effect, effect);
    assert_eq!(record.error, Some(error));
}

#[test]
fn copy_megabyte_fixture_reads_back_every_page() {
    let (mut disk, layout) = formatted();
    let bytes: Vec<u8> = (0..1024 * 1024).map(|at| (at ^ (at >> 9)) as u8).collect();
    seed_files(&mut disk, &layout, &[("source.bin", &bytes)]);
    let mut files =
        FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let root = Path::root();
    let copied = files
        .execute(
            &root,
            Request::Copy {
                source: "source.bin",
                destination: "target.bin",
                reference: None,
                overwrite: Overwrite::Deny,
            },
        )
        .unwrap();
    assert!(
        matches!(copied.result, Ok(Output::Copied{bytes: length, overwritten:false,..}) if length == bytes.len())
    );
    for (page, expected) in bytes.chunks(MAX_BYTES).enumerate() {
        let offset = page * MAX_BYTES;
        let output = files
            .execute(
                &root,
                Request::Read {
                    path: "target.bin",
                    offset: offset as u64,
                    limit: MAX_BYTES,
                    reference: None,
                },
            )
            .unwrap()
            .result
            .unwrap();
        assert!(
            matches!(output, Output::Read {bytes: page, eof}
            if page == expected && eof == (offset + expected.len() == bytes.len())),
            "offset={offset}"
        );
    }
}

#[test]
fn rename_flush_failure_keeps_both_paths_and_original_operation() {
    let (mut disk, layout) = with_directories(&["out"]);
    let root = Path::root();
    {
        let mut files =
            FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
        files
            .execute(&root, create("input.txt", "payload"))
            .unwrap()
            .result
            .unwrap();
    }
    let mut backend = fat::FatBackend::new(&mut disk, layout);
    backend.inject(Stage::DeviceFlush);
    let mut files = FileService::new(backend, BootId([2; 16])).unwrap();
    let reply = files
        .execute(
            &root,
            Request::Rename {
                source: "input.txt",
                destination: "out/output.txt",
                reference: None,
            },
        )
        .unwrap();
    let error = reply.result.unwrap_err();
    assert_eq!((error.code, error.stage), (Code::Io, Stage::DeviceFlush));
    assert_eq!(error.source.as_ref().unwrap().as_str(), "/data/input.txt");
    assert_eq!(
        error.object.as_ref().unwrap().as_str(),
        "/data/out/output.txt"
    );
    assert!(error.partial_effect.may_have_changed);
    assert!(!error.partial_effect.persistence_confirmed);
    assert_eq!(files.volume().unwrap().mount_state, MountState::Offline);
    let event = files.changes.iter().next().unwrap();
    assert_eq!(
        (event.generation, event.operation_id),
        (1, reply.operation_id)
    );
    assert_eq!(event.rename_source, error.source);
    assert_eq!(Some(&event.target), error.object.as_ref());
    assert_eq!(files.operations.iter().last().unwrap().error, Some(error));
}

#[test]
fn directory_mutations_keep_original_flush_failure_and_publish_possible_effect() {
    for (request, kind, path) in [
        (
            Request::CreateDirectory { path: "new" },
            RequestKind::CreateDirectory,
            "/data/new",
        ),
        (
            Request::Remove {
                path: "empty",
                reference: None,
            },
            RequestKind::Remove,
            "/data/empty",
        ),
    ] {
        let (mut disk, layout) = with_directories(&["empty"]);
        let mut backend = fat::FatBackend::new(&mut disk, layout);
        backend.inject(Stage::DeviceFlush);
        let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
        let reply = files.execute(&Path::root(), request).unwrap();
        let error = reply.result.unwrap_err();
        assert_eq!((error.code, error.stage), (Code::Io, Stage::DeviceFlush));
        assert!(error.partial_effect.may_have_changed);
        assert!(!error.partial_effect.persistence_confirmed);
        assert_eq!(
            error.partial_effect.created,
            kind == RequestKind::CreateDirectory
        );
        assert_eq!(files.volume().unwrap().mount_state, MountState::Offline);
        let event = files.changes.iter().last().unwrap();
        assert_eq!(
            (event.operation_id, event.request_kind, event.generation),
            (reply.operation_id, kind, 1)
        );
        assert_eq!(event.target.as_str(), path);
        let record = files.operations.iter().last().unwrap();
        assert_eq!(
            (record.id, record.status, &record.error),
            (reply.operation_id, Status::Failed, &Some(error))
        );
    }
}
#[test]
fn real_fat_backend_persists_reopens_and_rejects_alias_without_mutation() {
    let (mut d, layout) = formatted();
    let root = Path::root();
    {
        let mut s =
            FileService::new(fat::FatBackend::new(&mut d, layout), BootId([8; 16])).unwrap();
        let output = s
            .execute(&root, create("ReadMe.txt", "萝卜 test\n"))
            .unwrap()
            .result
            .unwrap();
        assert!(matches!(output, Output::Created(_)));
        let before = s.backend.as_ref().unwrap().device.writes;
        assert_eq!(
            s.execute(&root, create("README.TXT", "overwrite"))
                .unwrap()
                .result
                .unwrap_err()
                .code,
            Code::AlreadyExists
        );
        assert_eq!(s.backend.as_ref().unwrap().device.writes, before);
        assert_eq!(s.generation(), 1);
        assert_eq!(s.changes.iter().count(), 1);
        assert_eq!(
            s.execute(
                &root,
                Request::Read {
                    path: "missing",
                    offset: 0,
                    limit: 3,
                    reference: None
                }
            )
            .unwrap()
            .result
            .unwrap_err()
            .code,
            Code::NotFound
        );
        let output = s
            .execute(
                &root,
                Request::Read {
                    path: "readme.txt",
                    offset: 0,
                    limit: 64,
                    reference: None,
                },
            )
            .unwrap()
            .result
            .unwrap();
        assert_eq!(
            output,
            Output::Read {
                bytes: "萝卜 test\n".as_bytes().to_vec(),
                eof: true
            }
        );
    }
    let before = d.writes;
    let snapshot = d.sectors.clone();
    let mut s = FileService::new(fat::FatBackend::new(&mut d, layout), BootId([9; 16])).unwrap();
    assert_eq!(
        s.execute(
            &root,
            Request::Read {
                path: "ReadMe.txt",
                offset: 0,
                limit: 3,
                reference: None
            }
        )
        .unwrap()
        .result
        .unwrap(),
        Output::Read {
            bytes: "萝".as_bytes().to_vec(),
            eof: false
        }
    );
    drop(s);
    assert_eq!(d.writes, before);
    assert_eq!(d.sectors, snapshot);
}
#[test]
fn real_fat_sync_failures_remain_failed_with_changes_and_offline_state() {
    for stage in [Stage::FileSync, Stage::VolumeSync, Stage::DeviceFlush] {
        let (mut d, layout) = formatted();
        let mut backend = fat::FatBackend::new(&mut d, layout);
        backend.inject(stage);
        let mut s = FileService::new(backend, BootId([1; 16])).unwrap();
        let e = s
            .execute(&Path::root(), create("failed.txt", "payload"))
            .unwrap()
            .result
            .unwrap_err();
        assert_eq!(e.stage, stage);
        assert_eq!(e.partial_effect.written_bytes, 7);
        assert!(!e.partial_effect.persistence_confirmed);
        assert!(e.partial_effect.may_have_changed);
        assert_eq!(s.changes.iter().count(), 1);
        assert_eq!(s.volume().unwrap().mount_state, MountState::Offline);
    }
}

#[test]
fn real_directory_pages_preserve_entries_and_read_limits_are_explicit() {
    let (mut disk, layout) = formatted();
    let root = Path::root();
    let mut s = FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    for i in 0..201 {
        assert!(
            s.execute(&root, create(&alloc::format!("entry-{i:02}.txt"), "x"))
                .unwrap()
                .result
                .is_ok()
        );
    }
    let Output::List(first) = s
        .execute(
            &root,
            Request::List {
                path: ".",
                cursor: None,
            },
        )
        .unwrap()
        .result
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(first.entries.len(), 200);
    let cursor = first.next.as_ref().unwrap();
    let Output::List(last) = s
        .execute(
            &root,
            Request::List {
                path: ".",
                cursor: Some(cursor),
            },
        )
        .unwrap()
        .result
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(last.entries.len(), 1);
    assert!(last.next.is_none());
    for (i, e) in first.entries.iter().chain(last.entries.iter()).enumerate() {
        assert_eq!(e.name, alloc::format!("entry-{i:02}.txt"));
        assert_eq!(e.size_bytes, Some(1));
    }
    assert_eq!(
        s.execute(
            &root,
            Request::Read {
                path: "entry-00.txt",
                offset: 2,
                limit: 1,
                reference: None
            }
        )
        .unwrap()
        .result
        .unwrap_err()
        .code,
        Code::InvalidArgument
    );
    assert_eq!(
        s.execute(
            &root,
            Request::Read {
                path: "entry-00.txt",
                offset: 1,
                limit: 1,
                reference: None
            }
        )
        .unwrap()
        .result
        .unwrap(),
        Output::Read {
            bytes: Vec::new(),
            eof: true
        }
    );
    let too_big = "x".repeat(MAX_BYTES + 1);
    let before = s.backend.as_ref().unwrap().device.writes;
    assert_eq!(
        s.execute(&root, create("large.txt", &too_big))
            .unwrap()
            .result
            .unwrap_err()
            .code,
        Code::ResourceLimit
    );
    assert_eq!(s.backend.as_ref().unwrap().device.writes, before);
}

#[test]
fn real_prefix_read_checks_the_boundary_without_traversing_the_tail() {
    let (mut disk, layout) = formatted();
    let data = vec![b'z'; 2 * 1024 * 1024];
    seed_files(&mut disk, &layout, &[("large.txt", &data)]);
    let reads = disk.reads;
    let writes = disk.writes;
    let mut files =
        FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let result = files
        .execute(
            &Path::root(),
            Request::Read {
                path: "large.txt",
                offset: 0,
                limit: 65_536,
                reference: None,
            },
        )
        .unwrap()
        .result
        .unwrap();
    assert_eq!(
        result,
        Output::Read {
            bytes: data[..65_536].to_vec(),
            eof: false
        }
    );
    assert!(files.backend.as_ref().unwrap().device.reads - reads < 1024);
    assert_eq!(files.backend.as_ref().unwrap().device.writes, writes);
}
#[test]
fn full_volume_scan_is_bounded_without_inventing_a_no_space_cause() {
    let (mut disk, layout) = formatted();
    // 独立修改格式化 fixture：依据 BPB 取得 FAT 边界，把全部可分配项标为已占用。
    let boot = disk.sectors.get(&100).unwrap();
    let reserved = u16::from_le_bytes(boot[14..16].try_into().unwrap()) as u64;
    let copies = boot[16] as u64;
    let sectors = u32::from_le_bytes(boot[36..40].try_into().unwrap()) as u64;
    for lba in 100 + reserved..100 + reserved + copies * sectors {
        let sector = disk.sectors.entry(lba).or_insert([0; 512]);
        for entry in sector.chunks_exact_mut(4) {
            if entry == [0; 4] {
                entry.copy_from_slice(&0x0fff_ffffu32.to_le_bytes());
            }
        }
    }
    let mut s = FileService::new(fat::FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let e = s
        .execute(&Path::root(), create("no-space.txt", "x"))
        .unwrap()
        .result
        .unwrap_err();
    assert_eq!(e.code, Code::ResourceLimit);
    assert!(matches!(
        e.cause,
        Cause::Stream(crate::storage::stream::Error {
            cause: crate::storage::stream::Cause::Budget,
            ..
        })
    ));
    assert_eq!(e.stage, Stage::Write);
    assert_eq!(e.last_completed, Some(Stage::Create));
    assert!(e.partial_effect.created);
    assert_eq!(e.partial_effect.target_state, Some(TargetState::Unknown));
    assert_eq!(e.partial_effect.written_bytes, 0);
    assert!(!e.partial_effect.persistence_confirmed);
    assert_eq!(s.changes.iter().count(), 1);
    assert_eq!(s.volume().unwrap().mount_state, MountState::Offline);
}
