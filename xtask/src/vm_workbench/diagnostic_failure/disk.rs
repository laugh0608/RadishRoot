//! 文件区 FileSync 故障的离线盘面证据。仅在启动前预置、进程退出后只读核对。
use super::scenario::KEEP;
use crate::{
    boot_image::Manifest,
    config::Context,
    error::{Error, Result},
    process::Runner,
    vm_fat::{self, Expected, FatCheck},
};
use std::{fs, path::Path};

fn bad(detail: &str) -> Error {
    Error::new("a2-filesync-fat", detail)
}

pub(super) fn prepare(c: &Context, r: &mut Runner, m: &Manifest, disk: &Path) -> Result<()> {
    for mode in ["prepare", "verify"] {
        let output = vm_fat::tools_with_files(
            c,
            r,
            m,
            disk,
            FatCheck {
                mode,
                files: vec![Expected {
                    id: "keep",
                    path: "keep.json".into(),
                    bytes: KEEP.to_vec(),
                }],
                directories: vec![],
            },
        )?;
        if mode == "verify" && fs::read_to_string(output.join("paths.txt"))? != "::/keep.json\n" {
            return Err(bad("unexpected preflight listing"));
        }
    }
    Ok(())
}

pub(super) fn verify(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    disk: &Path,
    accepted: u64,
) -> Result<()> {
    let output = vm_fat::tools_with_files(
        c,
        r,
        m,
        disk,
        FatCheck {
            mode: "workbench-diagnostic-failure",
            files: vec![],
            directories: vec![],
        },
    )?;
    let exit = |name: &str| -> Result<u8> {
        fs::read_to_string(output.join(format!("{name}-exit.txt")))?
            .trim()
            .parse()
            .map_err(|_| bad("invalid tool exit status"))
    };
    let codes = [
        exit("paths")?,
        exit("keep-copy")?,
        exit("failed-copy")?,
        exit("fsck")?,
    ];
    r.record(&format!(
        "a2_filesync_observation={} mdir_exit={} keep_copy_exit={} failed_copy_exit={} fsck_exit={}",
        output.display(), codes[0], codes[1], codes[2], codes[3]
    ))?;
    if fs::metadata(output.join("keep.bin"))?.len() != KEEP.len() as u64 {
        return Err(bad("unrelated fixture length changed"));
    }
    let residual = fs::metadata(output.join("failed.bin"))?.len();
    let paths = fs::read_to_string(output.join("paths.txt"))?;
    let keep = fs::read(output.join("keep.bin"))?;
    let fsck = fs::read_to_string(output.join("fsck.txt"))?;
    for name in ["paths.txt", "keep.bin", "failed.bin", "fsck.txt"] {
        crate::digest(&output.join(name), r)?;
    }
    check(codes, &paths, &keep, accepted, residual, &fsck)?;
    r.record(&format!(
        "a2_filesync_fat=pass keep=exact offline=absent accepted_bytes={accepted} failed_file_bytes={residual} persistence=unknown fsck_exit=1 dirty=true unused_clusters=true"
    ))
}

fn check(
    codes: [u8; 4],
    paths: &str,
    keep: &[u8],
    accepted: u64,
    residual: u64,
    fsck: &str,
) -> Result<()> {
    if codes != [0, 0, 0, 1] {
        return Err(bad("unexpected listing, copy or fsck status"));
    }
    let mut names = paths.lines().collect::<Vec<_>>();
    names.sort_unstable();
    if names != ["::/failed.json", "::/keep.json"] || keep != KEEP {
        return Err(bad("unexpected paths or unrelated file changed"));
    }
    // 注入发生在写回目录项之前。已接受的诊断字节和目录项可见长度分别取证。
    if !(1..=65536).contains(&accepted) || residual != 0 {
        return Err(bad(
            "expected accepted bytes and a zero-length directory entry",
        ));
    }
    // 固定工具的只读检查须显示脏标记和未引用簇，不能只凭非零退出码认定故障符合预期。
    let unused = fsck.lines().any(|line| {
        line.strip_prefix("Reclaimed ")
            .and_then(|tail| tail.split_once(" unused cluster"))
            .is_some_and(|(n, _)| n.parse::<u64>().is_ok_and(|count| count > 0))
    });
    if !unused
        || !fsck
            .lines()
            .any(|line| line.starts_with("Dirty bit is set"))
        || !fsck
            .lines()
            .any(|line| line.starts_with("Leaving filesystem unchanged"))
    {
        return Err(bad("missing expected read-only FAT damage evidence"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODES: [u8; 4] = [0, 0, 0, 1];
    const PATHS: &str = "::/keep.json\n::/failed.json\n";
    const FSCK: &str = "Reclaimed 1 unused cluster (4096 bytes).\nDirty bit is set.\nLeaving filesystem unchanged.\n";

    #[test]
    fn zero_length_residue_is_distinct_from_accepted_bytes() {
        check(CODES, PATHS, KEEP, 2795, 0, FSCK).unwrap();
        for (accepted, residual) in [(0, 0), (65537, 0), (2795, 1), (2795, 2795)] {
            assert!(check(CODES, PATHS, KEEP, accepted, residual, FSCK).is_err());
        }
        for paths in [
            "::/keep.json\n",
            "::/failed.json\n",
            "::/failed.json\n::/keep.json\n::/offline.json\n",
            "::/keep.json\n::/keep.json\n::/failed.json\n",
        ] {
            assert!(check(CODES, paths, KEEP, 2795, 0, FSCK).is_err());
        }
        let mut damaged = KEEP.to_vec();
        damaged[0] ^= 1;
        assert!(check(CODES, PATHS, &damaged, 2795, 0, FSCK).is_err());
    }

    #[test]
    fn missing_file_or_unrelated_tool_failure_cannot_pass_as_filesync() {
        for codes in [
            [1, 0, 0, 1],
            [0, 1, 0, 1],
            [0, 0, 1, 1],
            [0, 0, 0, 0],
            [0, 0, 0, 2],
            [0, 0, 0, 127],
        ] {
            assert!(check(codes, PATHS, KEEP, 2795, 0, FSCK).is_err());
        }
        for fact in [
            "Dirty bit is set",
            "unused cluster",
            "Leaving filesystem unchanged",
        ] {
            assert!(check(CODES, PATHS, KEEP, 2795, 0, &FSCK.replace(fact, "")).is_err());
        }
        let missing = FSCK.replace("1 unused cluster", "0 unused clusters");
        assert!(check(CODES, PATHS, KEEP, 2795, 0, &missing).is_err());
    }
}
