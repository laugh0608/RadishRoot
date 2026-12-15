use super::*;
use crate::process;
use std::{os::unix::fs::symlink, path::PathBuf, time::Duration};

struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        Self(process::unique_directory(&tmp, "radishroot-install-test").unwrap())
    }
    fn package(&self) -> PathBuf {
        let p = self.0.join("target/xtask-1-2-3/package");
        fs::create_dir_all(&p).unwrap();
        for name in [
            "system.img",
            "manifest.json",
            "sources.sha256",
            "SHA256SUMS",
        ] {
            fs::write(p.join(name), b"abc").unwrap();
        }
        p
    }
    fn check_source(&self, input: &Path) -> Error {
        let dir = process::unique_directory(&self.0, "run").unwrap();
        let mut runner = Runner::new(dir.clone(), Duration::from_secs(10)).unwrap();
        let manifest =
            Manifest::load(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()).unwrap();
        let e = source::snapshot(&self.0, input, BLANK, &manifest, &mut runner).unwrap_err();
        assert!(!dir.join("target.raw").exists());
        e
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn private_disk_is_exclusive_and_never_reused() {
    let t = Tree::new();
    let path = t.0.join("target.raw");
    new_target(&path, 512).unwrap();
    assert_eq!(fs::read(&path).unwrap(), [0; 512]);
    fs::write(&path, b"retain").unwrap();
    assert!(new_target(&path, 512).is_err());
    assert_eq!(fs::read(path).unwrap(), b"retain");
}

#[test]
fn wrong_size_alias_and_links_fail_identity() {
    let t = Tree::new();
    let src = t.0.join("source");
    let dst = t.0.join("destination");
    new_target(&src, 512).unwrap();
    new_target(&dst, 512).unwrap();
    assert!(identities(&src, &dst, 512).is_ok());
    assert!(identities(&src, &src, 512).is_err());
    assert!(identities(&src, &dst, 1024).is_err());
    let link = t.0.join("alias");
    symlink(&src, &link).unwrap();
    assert!(identities(&src, &link, 512).is_err());
    assert!(new_target(&link, 512).is_err());
    fs::hard_link(&dst, t.0.join("linked")).unwrap();
    assert!(identities(&src, &dst, 512).is_err());
}

#[test]
fn package_must_be_local_complete_and_regular() {
    let t = Tree::new();
    let p = t.package();
    let alias = t.0.join("target/xtask-4-5-6");
    symlink(p.parent().unwrap(), &alias).unwrap();
    for path in [
        alias.join("package"),
        t.0.join("target"),
        t.0.join("package"),
        p.join("system.img"),
    ] {
        assert_eq!(t.check_source(&path).kind, "install-source");
    }
    let file = p.join("system.img");
    fs::remove_file(&file).unwrap();
    assert_eq!(t.check_source(&p).kind, "install-source");
    symlink(p.join("manifest.json"), &file).unwrap();
    assert!(t.check_source(&p).detail.contains("file type"));
}

#[test]
fn external_checksum_paths_are_never_followed() {
    let t = Tree::new();
    let p = t.package();
    fs::write(p.join("SHA256SUMS"), format!("{BLANK}  ../../missing\n")).unwrap();
    assert!(t.check_source(&p).detail.contains("checksum list"));
    let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fs::write(
        p.join("SHA256SUMS"),
        format!("{BLANK}  system.img\n{abc}  manifest.json\n{abc}  sources.sha256\n"),
    )
    .unwrap();
    assert_eq!(t.check_source(&p).kind, "install-source"); // malformed JSON with matching checksum
}

#[test]
fn ordered_guest_evidence_is_mandatory_even_after_clean_exit() {
    let sha = "a".repeat(64);
    let records = [
        "RR:INSTALL:LIVE boot=ram".to_string(),
        "RR:INSTALL:DISKS source=RR-T29-SOURCE target=RR-T29-TARGET bytes=1073741824".into(),
        format!("RR:INSTALL:SOURCE sha256={sha}"),
        format!("RR:INSTALL:BLANK sha256={BLANK}"),
        "RR:INSTALL:WRITE target=RR-T29-TARGET".into(),
        "RR:INSTALL:FLUSH".into(),
        format!("RR:INSTALL:READBACK sha256={sha}"),
        "[   80.123] reboot: Power down".into(),
    ];
    let text = records.join("\r\n");
    let check = |s: &str| validate_log(s, &sha, 1 << 30);
    check(&format!("\x1b[2J\r\n{text}")).unwrap();
    for record in &records {
        assert!(check(&text.replace(record, "")).is_err());
        assert!(check(&text.replace(record, &format!("{record}\n{record}"))).is_err());
    }
    for corrupted in [
        format!("\x1b[2J{text}"),
        text.replace("RR-T29-TARGET", "RR-T29-SOURCE"),
        text.replace(BLANK, &sha),
        text.replace(&sha, BLANK),
        text.replace("1073741824", "512"),
        text.replace(
            "RR:INSTALL:FLUSH",
            "RR:INSTALL:FAIL stage=flush writes=possible",
        ),
        format!("{text}\nRR:INSTALL:FAIL stage=readback"),
    ] {
        assert!(check(&corrupted).is_err());
    }
}

#[test]
fn installed_input_excludes_boot_media_source_and_unverified_runs() {
    let t = Tree::new();
    let pkg = t.package();
    let run = pkg.parent().unwrap();
    let disk = run.join("target.raw");
    fs::write(&disk, b"record").unwrap();
    let check = |path: &Path| source::run_artifact(&t.0, path, "target.raw");
    assert_eq!(check(&disk).unwrap(), disk);
    fs::write(run.join("live.initrd"), b"init").unwrap();
    for wrong in [
        pkg.join("system.img"),
        run.join("live.initrd"),
        pkg.join("target.raw"),
    ] {
        assert!(check(&wrong).is_err());
    }
    let other = t.0.join("target/xtask-4-5-6");
    fs::create_dir(&other).unwrap();
    symlink(&disk, other.join("target.raw")).unwrap();
    assert!(check(&other.join("target.raw")).is_err());
}
