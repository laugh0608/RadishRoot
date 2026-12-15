//! T29 only ever writes a freshly reserved disk in this invocation's private run directory.
pub(super) mod installed;
mod live;
mod trials;
pub(crate) use trials::Trial;
mod source;
#[cfg(test)]
mod tests;

use crate::{
    boot_image::Manifest,
    config::Context,
    digest,
    error::{Error, Result},
    package::layout,
    process::Runner,
    vm, vm_storage,
};
use std::{fs, os::unix::fs::MetadataExt, path::Path};

// VirtIO serial numbers label roles, independent of PCI enumeration.
const SOURCE: &str = "RR-T29-SOURCE";
const TARGET: &str = "RR-T29-TARGET";
// SHA-256 of 1 GiB of zeros. The disk size is locked by Manifest::load.
const BLANK: &str = "49bc20df15e412a64472421e13fe86ff1c5165e18b2afccf160d4dc19fe68a14";

fn new_target(path: &Path, bytes: u64) -> std::io::Result<()> {
    let f = fs::File::create_new(path)?;
    f.set_len(bytes)?;
    f.sync_all()?;
    Ok(())
}

fn identities(source: &Path, target: &Path, bytes: u64) -> Result<[(u64, u64); 2]> {
    let identity = |path: &Path| -> Result<_> {
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.nlink() != 1 || meta.len() != bytes {
            return Err(Error::new(
                "install-identity",
                format!("expected private {bytes}-byte disk: {}", path.display()),
            ));
        }
        Ok((meta.dev(), meta.ino()))
    };
    let ids = [identity(source)?, identity(target)?];
    if ids[0] == ids[1] {
        return Err(Error::new("install-identity", "source and target alias"));
    }
    Ok(ids)
}

fn write_steps(sha: &str, bytes: u64) -> [String; 5] {
    [
        "LIVE boot=ram".to_string(),
        format!("DISKS source={SOURCE} target={TARGET} bytes={bytes}"),
        format!("SOURCE sha256={sha}"),
        format!("BLANK sha256={BLANK}"),
        format!("WRITE target={TARGET}"),
    ]
}

fn validate_log(log: &str, sha: &str, bytes: u64) -> Result<()> {
    let mut records = log.lines().filter_map(|line| {
        if line.ends_with("] reboot: Power down") {
            Some("power-down")
        } else {
            line.strip_prefix("RR:INSTALL:")
        }
    });
    for expected in write_steps(sha, bytes).into_iter().chain([
        "FLUSH".to_string(),
        format!("READBACK sha256={sha}"),
        "power-down".to_string(),
    ]) {
        let got = records.next();
        if got != Some(&expected) {
            return Err(Error::new(
                "install-guest",
                format!("expected {expected}; received {got:?}; inspect install.log"),
            ));
        }
    }
    if records.next().is_some() {
        return Err(Error::new("install-guest", "unexpected trailing record"));
    }
    Ok(())
}

pub(super) fn execute(
    context: &Context,
    runner: &mut Runner,
    input: &Path,
    sha: &str,
    trial: Option<Trial>,
) -> Result<()> {
    let manifest = Manifest::load(&context.root)?;
    let bytes = manifest.number("disk_bytes")?;
    let source = source::snapshot(&context.root, input, sha, &manifest, runner)?;
    let machine = vm::machine(context, runner, &manifest, false)?;
    live::prepare(&context.root, &manifest, sha, runner)?;
    let target = runner.dir.join("target.raw");
    if let Some(trial) = trial {
        return trials::exercise(trial, &manifest, &machine, runner, sha);
    }
    new_target(&target, bytes)?;
    let ids = identities(&source, &target, bytes)?;
    if digest(&target, runner)? != BLANK {
        return Err(Error::new(
            "install-blank",
            "target contains non-zero bytes",
        ));
    }
    let plan = format!(
        "boot=ram source={SOURCE} readonly=true sha256={sha} target={TARGET} bytes={bytes} disk={}",
        target.display()
    );
    println!("{plan}");
    runner.record(&plan)?;
    runner.record(&format!("file_identities={ids:?} target_blank=true"))?;
    live::launch(&machine, &manifest, runner, None)?;
    // The guest is gone. Never allow a clean exit or a guest-only digest to stand in for readback.
    validate_log(&read_log(runner)?, sha, bytes)?;
    if identities(&source, &target, bytes)? != ids
        || digest(&source, runner)? != sha
        || digest(&target, runner)? != sha
    {
        return Err(Error::new(
            "install-readback",
            "identity or SHA-256 changed",
        ));
    }
    vm_storage::compare_unchanged(&source, &target)?;
    layout::verify(&target, &manifest)?;
    runner.record("install_verified=bytes+sha256+gpt independent_boot=not_run")?;
    println!("installed={} sha256={sha}", target.display());
    Ok(())
}

fn read_log(runner: &Runner) -> Result<String> {
    let log = runner.dir.join("install.log");
    if fs::metadata(&log)?.len() > 2 * 1024 * 1024 {
        return Err(Error::new("install-guest", "serial log exceeds limit"));
    }
    Ok(fs::read_to_string(log)?)
}
