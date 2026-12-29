//! 模拟默认启动探测。无卷从 GPT 解析结果开始，挂载失败经真实 FAT 适配器。
use super::{rejection::Case, rejection_host::run, *};
use crate::storage::{
    block::{self, BlockDevice},
    gpt,
};

struct StartupDisk<D> {
    device: D,
    unavailable: bool,
}

impl<D: BlockDevice> BlockDevice for StartupDisk<D> {
    fn info(&self) -> block::Info {
        block::Info {
            readonly: self.unavailable,
            ..self.device.info()
        }
    }
    fn read_blocks(&mut self, lba: u64, bytes: &mut [u8]) -> Result<(), block::Error> {
        assert!(!self.unavailable, "unverified layout used for DATA read");
        self.device.read_blocks(lba, bytes)
    }
    fn write_blocks(&mut self, _: u64, _: &[u8]) -> Result<(), block::Error> {
        panic!("write after startup failure")
    }
    fn flush(&mut self) -> Result<(), block::Error> {
        panic!("flush after startup failure")
    }
}

fn scenario(case: Case) {
    let (mut disk, layout) = formatted();
    let result = if case == Case::NoVolume {
        Err(gpt::Error::Invalid {
            primary: gpt::Issue::HeaderCrc,
            backup: gpt::Issue::HeaderCrc,
        })
    } else {
        for lba in [layout.data_start, layout.data_start + 6] {
            let mut sector = [0; 512];
            disk.read_blocks(lba, &mut sector).unwrap();
            assert_eq!(&sector[11..13], &512_u16.to_le_bytes());
            sector[11..13].fill(0);
            disk.write_blocks(lba, &sector).unwrap();
        }
        Ok(layout)
    };
    let mut disk = StartupDisk {
        device: disk,
        unavailable: case == Case::NoVolume,
    };
    let mut files =
        FileService::new(FatBackend::from_gpt(&mut disk, result), BootId([1; 16])).unwrap();
    let v = run(case, &mut files);
    let first = files.volume_failure().unwrap();
    assert_eq!(first.sequence, 1);
    assert_eq!(files.generation(), 0);
    assert_eq!(files.next_operation_id().unwrap().sequence, 5);
    let denied = v.results[0].reply.operation_id.unwrap();
    assert_eq!(denied.sequence, 3);
    assert_eq!(
        v.file_detail_operation(),
        Some(if case == Case::NoVolume {
            first
        } else {
            denied
        })
    );
}

mod no_volume {
    #[test]
    fn scenario_trace() {
        super::scenario(super::Case::NoVolume);
    }
}

mod mount {
    #[test]
    fn scenario_trace() {
        super::scenario(super::Case::MountFailure);
    }
}
