//! 后端直接看到只读块设备。预置之后，任何块写入都会使测试失败。
use super::{
    rejection::{Case, readonly::KEEP},
    rejection_host::run,
    *,
};
use crate::storage::block::{self, BlockDevice};

struct ReadOnly<D>(D);

impl<D: BlockDevice> BlockDevice for ReadOnly<D> {
    fn info(&self) -> block::Info {
        block::Info {
            readonly: true,
            ..self.0.info()
        }
    }
    fn read_blocks(&mut self, lba: u64, bytes: &mut [u8]) -> Result<(), block::Error> {
        self.0.read_blocks(lba, bytes)
    }
    fn write_blocks(&mut self, _: u64, _: &[u8]) -> Result<(), block::Error> {
        panic!("unexpected write to the read-only fixture")
    }
    fn flush(&mut self) -> Result<(), block::Error> {
        self.0.flush()
    }
}

#[test]
fn scenario_trace() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("keep.json", KEEP)]);
    let mut disk = ReadOnly(disk);
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let v = run(Case::ReadOnly, &mut files);
    let first = v.results[0].reply.operation_id.unwrap();
    assert_eq!(first.sequence, 3);
    assert_eq!(files.volume_failure(), None);
    assert_eq!(files.generation(), 0);
    let Err(shell::Error::Service(error)) = &v.results[0].reply.result else {
        panic!("missing rejected export");
    };
    assert_eq!(error.code, Code::ReadOnly);
    assert_eq!(error.stage, Stage::Validate);
    assert!(!error.partial_effect.may_have_changed);
    assert!(matches!(
        &v.results[1].reply.result,
        Ok(shell::Output::Explanation { record, .. }) if record.id == first
    ));
    assert_eq!(v.results[4].reply.operation_id.unwrap().sequence, 4);
}
