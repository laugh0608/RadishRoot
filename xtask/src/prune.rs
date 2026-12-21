use crate::error::{Error, Result};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub deleted: usize,
    pub kept_newest: usize,
    pub kept_referenced: usize,
    pub freed_bytes: u64,
}

pub fn execute(root: &Path, keep: usize, dry_run: bool) -> Result<Summary> {
    let target = root.join("target");
    if !target.exists() {
        println!("prune: target directory does not exist; nothing to clean");
        return Ok(Summary {
            deleted: 0,
            kept_newest: 0,
            kept_referenced: 0,
            freed_bytes: 0,
        });
    }
    let meta = fs::symlink_metadata(&target)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(Error::new(
            "output-path",
            format!("not a real directory: {}", target.display()),
        ));
    }

    let referenced = collect_referenced_runs(root)?;
    let mut runs = collect_xtask_runs(&target)?;
    runs.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| b.name.cmp(&a.name))
    });

    let mut summary = Summary {
        deleted: 0,
        kept_newest: 0,
        kept_referenced: 0,
        freed_bytes: 0,
    };

    for (index, run) in runs.iter().enumerate() {
        if index < keep {
            summary.kept_newest += 1;
            continue;
        }
        if referenced.contains(&run.name) {
            summary.kept_referenced += 1;
            continue;
        }
        let bytes = dir_size(&run.path)?;
        if dry_run {
            println!("would-remove {} ({bytes} bytes)", run.path.display());
        } else {
            fs::remove_dir_all(&run.path)?;
        }
        summary.deleted += 1;
        summary.freed_bytes = summary.freed_bytes.saturating_add(bytes);
    }

    println!(
        "prune: deleted={} kept_newest={} kept_referenced={} freed_mib={:.1} dry_run={}",
        summary.deleted,
        summary.kept_newest,
        summary.kept_referenced,
        summary.freed_bytes as f64 / (1024.0 * 1024.0),
        dry_run
    );
    Ok(summary)
}

struct RunDir {
    name: String,
    path: PathBuf,
    modified: SystemTime,
}

fn collect_xtask_runs(target: &Path) -> Result<Vec<RunDir>> {
    let mut runs = Vec::new();
    for entry in fs::read_dir(target)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() || !file_type.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !is_xtask_run_name(&name) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        runs.push(RunDir {
            name,
            path: entry.path(),
            modified,
        });
    }
    Ok(runs)
}

fn is_xtask_run_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("xtask-") else {
        return false;
    };
    let mut parts = rest.split('-');
    let Some(a) = parts.next() else {
        return false;
    };
    let Some(b) = parts.next() else {
        return false;
    };
    let Some(c) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    [a, b, c]
        .iter()
        .all(|p| !p.is_empty() && p.bytes().all(|ch| ch.is_ascii_digit()))
}

fn collect_referenced_runs(root: &Path) -> Result<HashSet<String>> {
    let mut found = HashSet::new();
    for subdir in ["docs", "evidence"] {
        let dir = root.join(subdir);
        if dir.is_dir() {
            scan_text_tree(&dir, &mut found)?;
        }
    }
    Ok(found)
}

fn scan_text_tree(dir: &Path, found: &mut HashSet<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() {
            scan_text_tree(&path, found)?;
        } else if kind.is_file()
            && is_reference_text_file(&path)
            && let Ok(content) = fs::read_to_string(&path)
        {
            extract_xtask_names(&content, found);
        }
    }
    Ok(())
}

fn is_reference_text_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("md" | "txt" | "json" | "log" | "sh" | "py")
    )
}

fn extract_xtask_names(text: &str, found: &mut HashSet<String>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while let Some(pos) = text[i..].find("xtask-") {
        let start = i + pos;
        let mut end = start + "xtask-".len();
        while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'-') {
            end += 1;
        }
        let candidate = text[start..end].trim_end_matches('-');
        if is_xtask_run_name(candidate) {
            found.insert(candidate.to_owned());
        }
        i = start + "xtask-".len();
    }
}

fn dir_size(path: &Path) -> Result<u64> {
    let mut total = 0u64;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            total = total.saturating_add(dir_size(&entry.path())?);
        } else if kind.is_file() {
            total = total.saturating_add(entry.metadata()?.len());
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "radishroot-prune-{label}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn keeps_newest_and_doc_referenced_runs_while_ignoring_non_runs() {
        let root = temp_root("keep");
        let target = root.join("target");
        fs::create_dir_all(target.join("debug")).unwrap();
        fs::write(target.join("debug/keep.bin"), b"1234").unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(
            root.join("docs/ref.md"),
            "retain target/xtask-10-100-0/package for audit\n",
        )
        .unwrap();

        for (name, bytes) in [
            ("xtask-10-100-0", b"aaaa".as_slice()),
            ("xtask-11-200-0", b"bbbbbb".as_slice()),
            ("xtask-12-300-0", b"cccccccc".as_slice()),
            ("xtask-13-400-0", b"dd".as_slice()),
        ] {
            let run = target.join(name);
            fs::create_dir_all(&run).unwrap();
            fs::write(run.join("data.bin"), bytes).unwrap();
            std::thread::sleep(Duration::from_millis(15));
        }

        let dry = execute(&root, 1, true).unwrap();
        assert_eq!(dry.deleted, 2);
        assert_eq!(dry.kept_newest, 1);
        assert_eq!(dry.kept_referenced, 1);
        assert!(target.join("xtask-11-200-0").exists());

        let actual = execute(&root, 1, false).unwrap();
        assert_eq!(actual, dry);
        assert!(target.join("debug/keep.bin").exists());
        assert!(target.join("xtask-13-400-0").exists());
        assert!(target.join("xtask-10-100-0").exists());
        assert!(!target.join("xtask-11-200-0").exists());
        assert!(!target.join("xtask-12-300-0").exists());

        fs::remove_dir_all(&root).unwrap();
    }
}
