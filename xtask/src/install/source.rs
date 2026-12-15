//! Only snapshot an existing package from this checkout. Never use a checksum file as a list of paths.
use crate::{
    boot_image::Manifest,
    digest,
    error::{Error, Result},
    package::{self, layout},
    process::{self, Runner},
};
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

fn invalid(reason: &str) -> Error {
    Error::new("install-source", reason)
}

pub(super) fn run_artifact(root: &Path, input: &Path, name: &str) -> Result<PathBuf> {
    let target = root.join("target");
    let path = root.join(input);
    let dir = path
        .parent()
        .filter(|dir| dir.parent() == Some(&target))
        .ok_or_else(|| invalid("expected an artifact in target/xtask-*"))?;
    let run = dir
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("xtask-"))
        .ok_or_else(|| invalid("unknown run directory"))?;
    if path.file_name().is_none_or(|n| n != name)
        || run.split('-').count() != 3
        || run
            .split('-')
            .any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(invalid("expected an artifact in target/xtask-*"));
    }
    if path.canonicalize()? != path {
        return Err(invalid("artifact must not resolve through symlinks"));
    }
    Ok(path)
}
fn package_path(root: &Path, input: &Path) -> Result<PathBuf> {
    let path = run_artifact(root, input, "package")?;
    if fs::read_dir(&path)?.take(5).count() != 4 {
        return Err(invalid("expected a real four-file package directory"));
    }
    Ok(path)
}

fn copy_input(dir: &Path, dest: &Path, name: &str, limit: u64) -> Result<()> {
    let file = dir.join(name);
    let meta = fs::symlink_metadata(&file)?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() == 0 || meta.len() > limit {
        return Err(invalid("invalid file type, link count or input size"));
    }
    fs::copy(file, dest.join(name))?;
    Ok(())
}

pub(super) fn snapshot(
    root: &Path,
    input: &Path,
    sha: &str,
    manifest: &Manifest,
    runner: &mut Runner,
) -> Result<PathBuf> {
    let dir = package_path(root, input)?;
    let out = runner.dir.join("input");
    fs::create_dir(&out)?;
    let bytes = manifest.number("disk_bytes")?;
    for (name, limit) in [
        ("manifest.json", 65536),
        ("SHA256SUMS", 1024),
        ("sources.sha256", 2 * 1024 * 1024),
        ("system.img", bytes),
    ] {
        copy_input(&dir, &out, name, limit)?;
    }
    process::reject_output_symlinks(&out)?;
    let metadata = out.join("manifest.json");
    let manifest_hash = digest(&metadata, runner)?;
    let sources_hash = digest(&out.join("sources.sha256"), runner)?;
    let listing = package::checksum_list(sha, &manifest_hash, &sources_hash);
    if fs::read_to_string(out.join("SHA256SUMS"))? != listing {
        return Err(invalid(
            "package checksum list does not match trusted image or actual files",
        ));
    }
    let data: Value =
        serde_json::from_slice(&fs::read(metadata)?).map_err(|e| invalid(&e.to_string()))?;
    if data["schema_version"] != 1
        || data["source"]["checksums"] != "sources.sha256"
        || data["image"] != package::image_metadata(manifest, sha)?
    {
        return Err(invalid("unexpected T28 manifest or partition geometry"));
    }
    let path = out.join("system.img");
    if digest(&path, runner)? != sha {
        return Err(invalid("image differs from trusted SHA-256"));
    }
    layout::verify(&path, manifest)?;
    runner.record(&format!(
        "install_source={} sha256={sha} manifest_sha256={manifest_hash} bytes={bytes}",
        dir.display()
    ))?;
    Ok(path)
}
