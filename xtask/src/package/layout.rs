//! 只接受项目固定的 512 字节扇区、128 项 GPT。偏移及读取长度均从已锁定的清单推导。
//! 不按可能损坏的盘头分配缓冲区，也不接受工具从单份有效表恢复出的降级结果。
use crate::{
    boot_image::Manifest,
    error::{Error, Result},
    vm_storage::crc,
};
use std::{
    fs::{self, File},
    os::unix::fs::FileExt,
    path::Path,
};

const SECTOR: u64 = 512;
const ENTRIES: usize = 128 * 128;
const TABLE_SECTORS: u64 = ENTRIES as u64 / SECTOR;
// EFI System 和 Microsoft Basic Data 的分区类型 GUID，按 GPT 字节序。
const ESP: [u8; 16] = 0x28732ac1_1ff8_d211_ba4b_00a0c93ec93bu128.to_be_bytes();
const DATA: [u8; 16] = 0xa2a0d0eb_e5b9_3344_87c0_68b6b72699c7u128.to_be_bytes();

pub(crate) fn verify(path: &Path, manifest: &Manifest) -> Result<()> {
    let size = manifest.number("disk_bytes")?;
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() != size {
        return Err(Error::new(
            "package-image",
            format!("expected {size} bytes in regular file {}", path.display()),
        ));
    }
    let disk = File::open(path)?;
    let last = size / SECTOR - 1;
    let mut mbr = [0; 512];
    disk.read_exact_at(&mut mbr, 0)?;
    if mbr[510..] != [0x55, 0xaa]
        || mbr[450] != 0xee
        || mbr[454..458] != 1u32.to_le_bytes()
        || mbr[458..462] != (last as u32).to_le_bytes()
        || mbr[462..510] != [0; 48]
    {
        return Err(Error::new("package-gpt", "invalid protective MBR"));
    }
    let primary = table(&disk, 1, last, 2, last)?;
    let backup = table(&disk, last, 1, last - TABLE_SECTORS, last)?;
    if primary != backup {
        return Err(Error::new(
            "package-gpt",
            "disk GUID or partition entries disagree",
        ));
    }
    let (_, entries) = primary;
    let start = manifest.number("esp_start")?;
    let data = manifest.number("data_start")?;
    partition(
        &entries[..128],
        ESP,
        "ESP",
        start,
        start + manifest.number("esp_sectors")? - 1,
    )?;
    partition(
        &entries[128..256],
        DATA,
        "DATA",
        data,
        manifest.number("last_lba")?,
    )?;
    if entries[16..32] == entries[144..160] || entries[256..].iter().any(|&b| b != 0) {
        return Err(Error::new(
            "package-gpt",
            "duplicate GUID or unexpected partition",
        ));
    }
    Ok(())
}

fn table(disk: &File, current: u64, other: u64, at: u64, last: u64) -> Result<([u8; 16], Vec<u8>)> {
    let mut h = [0; 512];
    disk.read_exact_at(&mut h, current * SECTOR)?;
    let stored_crc = u32::from_le_bytes(h[16..20].try_into().unwrap());
    h[16..20].fill(0);
    let mut guid = [0; 16];
    guid.copy_from_slice(&h[56..72]);
    if &h[..8] != b"EFI PART"
        || h[8..12] != 0x10000u32.to_le_bytes()
        || h[12..16] != 92u32.to_le_bytes()
        || crc(&h[..92]) != stored_crc
        || h[20..24] != [0; 4]
        || h[24..32] != current.to_le_bytes()
        || h[32..40] != other.to_le_bytes()
        || h[40..48] != (2 + TABLE_SECTORS).to_le_bytes()
        || h[48..56] != (last - TABLE_SECTORS - 1).to_le_bytes()
        || guid == [0; 16]
        || h[72..80] != at.to_le_bytes()
        || h[80..84] != 128u32.to_le_bytes()
        || h[84..88] != 128u32.to_le_bytes()
    {
        return Err(Error::new(
            "package-gpt",
            format!("invalid header at LBA {current}"),
        ));
    }
    let mut entries = vec![0; ENTRIES];
    disk.read_exact_at(&mut entries, at * SECTOR)?;
    if h[88..92] != crc(&entries).to_le_bytes() {
        return Err(Error::new(
            "package-gpt",
            format!("bad partition array CRC at LBA {at}"),
        ));
    }
    Ok((guid, entries))
}

fn partition(entry: &[u8], kind: [u8; 16], name: &str, start: u64, end: u64) -> Result<()> {
    let mut label = [0; 72];
    for (dst, unit) in label
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(name.encode_utf16())
    {
        dst.copy_from_slice(&unit.to_le_bytes());
    }
    if entry[..16] != kind
        || entry[16..32] == [0; 16]
        || entry[32..40] != start.to_le_bytes()
        || entry[40..48] != end.to_le_bytes()
        || entry[48..56] != [0; 8]
        || entry[56..] != label
    {
        return Err(Error::new(
            "package-gpt",
            format!("expected {name} at LBA {start}..={end}"),
        ));
    }
    Ok(())
}
