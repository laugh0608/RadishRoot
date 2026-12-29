//! 内存 FAT 上用第二个 Shell 填充同一服务的操作记录。只允许对夹具的读访问。
use super::{
    rejection::{Case, capacity::*},
    rejection_host::{emit, run},
    *,
};
use crate::storage::block::{self, BlockDevice};

struct Guard<D>(D);
impl<D: BlockDevice> BlockDevice for Guard<D> {
    fn info(&self) -> block::Info {
        self.0.info()
    }
    fn read_blocks(&mut self, lba: u64, bytes: &mut [u8]) -> Result<(), block::Error> {
        self.0.read_blocks(lba, bytes)
    }
    fn write_blocks(&mut self, _: u64, _: &[u8]) -> Result<(), block::Error> {
        panic!("capacity rejection wrote to the fixture")
    }
    fn flush(&mut self) -> Result<(), block::Error> {
        self.0.flush()
    }
}

pub(super) fn preload(files: &mut FileService<impl Backend>) {
    let mut console = Shell::new();
    for _ in 0..LOAD {
        let reply = console.execute_borrowed(INVALID, files).unwrap();
        emit(Case::Capacity, "UART", &reply);
    }
    let history = console.execute_borrowed("history", files).unwrap();
    emit(Case::Capacity, "UART", &history);
    assert_eq!(files.operations.evicted, 5);
    assert_eq!(files.operations.iter().len(), 256);
}

pub(super) fn checkpoint(v: &View, files: &FileService<impl Backend>, submitted: usize) {
    assert_eq!(files.next_operation_id().unwrap().sequence, NEXT);
    assert_eq!(files.generation(), 0);
    assert_eq!(files.operations.evicted, 5);
    assert_eq!(v.shell.history().len(), submitted);
    if submitted > 0 {
        assert!(v.dialog.is_none());
        assert_eq!(v.file_detail_operation(), None);
        assert!(
            !Layout::new(v)
                .controls
                .iter()
                .any(|(f, _)| *f == Focus::FileDetails)
        );
    }
}

#[test]
fn scenario_trace() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("keep.json", KEEP)]);
    let mut disk = Guard(disk);
    assert!(!disk.info().readonly);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let v = run(Case::Capacity, &mut files);
    assert_eq!(
        v.results
            .back()
            .unwrap()
            .reply
            .operation_id
            .unwrap()
            .sequence,
        NEXT
    );
    assert_eq!(files.generation(), 0);
}
