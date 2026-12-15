//! 合成盘只写本次临时目录的首尾扇区。固定 CRC 由 Python struct + zlib 独立计算。
use super::*;
use std::{
    fs::File,
    os::unix::fs::{FileExt, symlink},
    path::PathBuf,
    time::Duration,
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        Self(process::unique_directory(&tmp, "radishroot-t28-test").unwrap())
    }
    fn runner(&self) -> Runner {
        Runner::new(self.0.clone(), Duration::from_secs(10)).unwrap()
    }
    fn stage(&self) -> PathBuf {
        let path = self.0.join("package.partial");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("system.img"), b"abc").unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
#[test]
fn only_complete_verified_files_become_a_package() {
    let tmp = Fixture::new();
    let stage = tmp.stage();
    let metadata = json!({"image":{"sha256":ABC}});
    publish(&stage, &mut tmp.runner(), &metadata, "source\n").unwrap();
    assert!(!stage.exists());
    let out = tmp.0.join("package");
    assert_eq!(fs::read(out.join("system.img")).unwrap(), b"abc");
    let listing = fs::read_to_string(out.join("SHA256SUMS")).unwrap();
    assert_eq!(listing.lines().count(), 3);
    assert_eq!(
        listing.lines().next().unwrap(),
        format!("{ABC}  system.img")
    );
    assert!(listing.lines().nth(1).unwrap().ends_with("  manifest.json"));
    assert!(
        listing
            .lines()
            .nth(2)
            .unwrap()
            .ends_with("  sources.sha256")
    );
}

#[test]
fn modified_image_fails_readback_and_preserves_evidence() {
    let tmp = Fixture::new();
    let stage = tmp.stage();
    fs::write(stage.join("system.img"), b"abd").unwrap();
    let err = publish(
        &stage,
        &mut tmp.runner(),
        &json!({"image":{"sha256":ABC}}),
        "source\n",
    )
    .unwrap_err();
    assert_eq!(err.kind, "child-failed");
    assert!(stage.join("SHA256SUMS").exists());
    assert!(!tmp.0.join("package").exists());
}

#[test]
fn existing_destination_and_symlink_are_never_overwritten() {
    let tmp = Fixture::new();
    let stage = tmp.stage();
    let mut runner = tmp.runner();
    let out = tmp.0.join("package");
    let metadata = json!({"image":{"sha256":ABC}});
    fs::create_dir(&out).unwrap();
    assert_eq!(
        publish(&stage, &mut runner, &metadata, "")
            .unwrap_err()
            .kind,
        "package-output"
    );
    fs::remove_dir(&out).unwrap();
    let protected = tmp.0.join("developer.data");
    fs::write(&protected, b"marker").unwrap();
    symlink(&protected, stage.join("manifest.json")).unwrap();
    assert!(publish(&stage, &mut runner, &metadata, "").is_err());
    assert_eq!(fs::read(protected).unwrap(), b"marker");
    assert!(!out.exists());
}

fn manifest() -> Manifest {
    Manifest::load(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()).unwrap()
}

#[test]
fn missing_and_changed_boot_materials_are_rejected() {
    let tmp = Fixture::new();
    let mut runner = tmp.runner();
    let efi = tmp.0.join("BOOTX64.EFI");
    let check = |runner: &mut Runner| manifest().hash(runner, &efi, "limine_efi_sha256");
    assert!(check(&mut runner).is_err());
    fs::write(&efi, b"not firmware").unwrap();
    assert_eq!(check(&mut runner).unwrap_err().kind, "boot-asset-hash");
}

// 两张表使用独立的固定值。错位用例重算两份 CRC，确认校验器确实检查分区终点。
fn fixture_gpt(disk: &File, shifted: bool) {
    let mut mbr = [0; 512];
    mbr[450] = 0xee;
    mbr[454..458].copy_from_slice(&1u32.to_le_bytes());
    mbr[458..462].copy_from_slice(&2097151u32.to_le_bytes());
    mbr[510..].copy_from_slice(&[0x55, 0xaa]);
    disk.write_all_at(&mbr, 0).unwrap();
    let mut entries = [0; 16384];
    entries[..16].copy_from_slice(&[
        40, 115, 42, 193, 31, 248, 210, 17, 186, 75, 0, 160, 201, 62, 201, 59,
    ]);
    entries[16..32].fill(1);
    entries[32..40].copy_from_slice(&2048u64.to_le_bytes());
    entries[40..48].copy_from_slice(&264191u64.to_le_bytes());
    entries[56..62].copy_from_slice(b"E\0S\0P\0");
    entries[128..144].copy_from_slice(&[
        162, 160, 208, 235, 229, 185, 51, 68, 135, 192, 104, 182, 183, 38, 153, 199,
    ]);
    entries[144..160].fill(2);
    entries[160..168].copy_from_slice(&264192u64.to_le_bytes());
    entries[168..176].copy_from_slice(&(2097118 - u64::from(shifted)).to_le_bytes());
    entries[184..192].copy_from_slice(b"D\0A\0T\0A\0");
    let crc = if shifted {
        vm_storage::crc(&entries)
    } else {
        0x11bbd8c1
    };
    for (current, other, at, expected) in [
        (1u64, 2097151u64, 2u64, 0x3424a84eu32),
        (2097151, 1, 2097119, 0xacded992),
    ] {
        let mut h = [0; 92];
        h[..8].copy_from_slice(b"EFI PART");
        h[10] = 1;
        h[12] = 92;
        h[24..32].copy_from_slice(&current.to_le_bytes());
        h[32..40].copy_from_slice(&other.to_le_bytes());
        h[40] = 34;
        h[48..56].copy_from_slice(&2097118u64.to_le_bytes());
        h[56..72].fill(3);
        h[72..80].copy_from_slice(&at.to_le_bytes());
        h[80] = 128;
        h[84] = 128;
        h[88..].copy_from_slice(&crc.to_le_bytes());
        let checksum = if shifted {
            vm_storage::crc(&h)
        } else {
            expected
        };
        h[16..20].copy_from_slice(&checksum.to_le_bytes());
        disk.write_all_at(&h, current * 512).unwrap();
        disk.write_all_at(&entries, at * 512).unwrap();
    }
}

#[test]
fn gpt_requires_both_headers_arrays_and_exact_boundaries() {
    let tmp = Fixture::new();
    let path = tmp.0.join("synthetic.img");
    let disk = File::create_new(&path).unwrap();
    let m = manifest();
    assert_eq!(layout::verify(&path, &m).unwrap_err().kind, "package-image");
    disk.set_len(1 << 30).unwrap();
    fixture_gpt(&disk, false);
    layout::verify(&path, &m).unwrap();
    for offset in [510, 512 + 16, 1024, 2097119 * 512, 2097151 * 512 + 16] {
        disk.write_all_at(&[0], offset).unwrap();
        assert_eq!(
            layout::verify(&path, &m).unwrap_err().kind,
            "package-gpt",
            "offset {offset}"
        );
        fixture_gpt(&disk, false);
    }
    fixture_gpt(&disk, true);
    let err = layout::verify(&path, &m).unwrap_err();
    assert!(err.detail.contains("expected DATA"), "{err}");
}

#[test]
fn startup_requires_a_completed_empty_listing_before_user_input() {
    let pending = "RR:T10:FRAME events=0 pending=1 entries=0 list_ok=1\n";
    let ready = "RR:T10:FRAME events=0 pending=0 entries=0 list_ok=1\n";
    verify_startup(&format!("{pending}{ready}")).unwrap();
    for broken in [
        pending.to_owned(),
        ready.replace("events=0", "events=1"),
        ready.replace("entries=0", "entries=1"),
        ready.replace("list_ok=1", "list_ok=0"),
        format!("{}{ready}", ready.replace("list_ok=1", "list_ok=0")),
    ] {
        assert_eq!(verify_startup(&broken).unwrap_err().kind, "package-boot");
    }
}
