//! 安装后只从独立副本启动，不接入 Linux 内核、安装源或第二张引导盘。
use super::{source, validate_log};
use crate::{
    boot_image::Manifest,
    config::Context,
    digest,
    error::{Error, Result},
    package,
    process::Runner,
    vm::{self, BootSpec},
    vm_storage, vm_workbench,
};
use std::{fs, os::unix::fs::MetadataExt, path::Path};

fn invalid(message: &str) -> Error {
    Error::new("installed-disk", message)
}

fn record(dir: &Path, name: &str) -> Result<String> {
    let path = dir.join(name);
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
        return Err(invalid("invalid installation record"));
    }
    Ok(fs::read_to_string(path)?)
}

fn check_receipt(steps: &str, sha: &str, bytes: u64) -> Result<()> {
    let mut sources = steps
        .lines()
        .filter(|line| line.starts_with("install_source="));
    let manifest_hash = sources
        .next()
        .and_then(|s| s.rsplit_once(&format!(" sha256={sha} manifest_sha256=")))
        .and_then(|(_, tail)| tail.strip_suffix(&format!(" bytes={bytes}")));
    let completed = steps.ends_with(concat!(
        "install_verified=bytes+sha256+gpt independent_boot=not_run\n",
        "result=success (scope recorded by action)\n"
    ));
    if !completed
        || sources.next().is_some()
        || manifest_hash.is_none_or(|h| h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(invalid(
            "missing verified installation receipt for this image",
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Check {
    Workbench,
    PowerCycles,
}

pub(crate) fn verify(
    context: &Context,
    runner: &mut Runner,
    input: &Path,
    sha: &str,
    check: Check,
) -> Result<()> {
    let manifest = Manifest::load(&context.root)?;
    let bytes = manifest.number("disk_bytes")?;
    let original = source::run_artifact(&context.root, input, "target.raw")?;
    let meta = fs::symlink_metadata(&original)?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() != bytes {
        return Err(invalid("expected a private installation disk"));
    }
    let dir = original
        .parent()
        .ok_or_else(|| invalid("no run directory"))?;
    check_receipt(&record(dir, "steps.txt")?, sha, bytes)?;
    validate_log(&record(dir, "install.log")?, sha, bytes)?;
    if digest(&original, runner)? != sha {
        return Err(invalid("installed disk does not match expected image"));
    }
    package::layout::verify(&original, &manifest)?;
    runner.record(&format!(
        "installed_input={} sha256={sha} boot=single fresh_vars=true",
        original.display()
    ))?;
    let machine = vm::machine(context, runner, &manifest, true)?;
    let status = match check {
        Check::PowerCycles => {
            use vm_workbench::at21;
            at21::execute(
                context,
                runner,
                &manifest,
                &machine,
                at21::Source::Installed(&original),
            )?;
            "installed_cycles=verified single_disk=true isolated_interruption=true original=unchanged"
        }
        Check::Workbench => {
            verify_workbench(context, runner, &manifest, &machine, &original, sha)?;
            "installed_path=verified pristine=true demo=true reopen=true capacity=true original=unchanged"
        }
    };
    if digest(&original, runner)? != sha {
        return Err(invalid("installation changed during validation"));
    }
    runner.record(status)?;
    match check {
        Check::PowerCycles => {
            println!("AT21 installed disk verified: normal cycles and isolated interruption")
        }
        Check::Workbench => println!(
            "Installed disk verified: single-drive boot, workbench, independent FAT, restart, copy failure"
        ),
    }
    Ok(())
}

fn verify_workbench(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &vm::Machine,
    original: &Path,
    sha: &str,
) -> Result<()> {
    let disk = vm_storage::clone_sparse(original, runner)?;
    vm_storage::compare_unchanged(original, &disk)?;
    let output = vm::boot_workbench_scenario(
        runner,
        manifest,
        machine,
        BootSpec {
            boot_disk: &disk,
            data_disk: None,
            readonly: true,
            mode: "",
        },
        vm_workbench::READ_ONLY_POWER,
    )?;
    vm_storage::validate(&output, "")?;
    package::verify_startup(&output)?;
    if digest(&disk, runner)? != sha {
        return Err(invalid("pristine boot changed disk"));
    }
    runner.record("installed_pristine=verified entries=0 sync=true guest_shutdown=true")?;
    vm_workbench::execute_demo(
        context,
        runner,
        manifest,
        machine,
        &disk,
        vm_workbench::DemoMode::Installed,
    )?;
    vm_workbench::write_failures::installed_capacity(context, runner, manifest, machine, &disk)?;
    vm_storage::compare_unchanged(original, &disk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_must_match_the_successful_installer_and_expected_image() {
        let sha = "d".repeat(64);
        let steps = format!(
            "install_source=/run/package sha256={sha} manifest_sha256={} bytes=1073741824\ninstall_verified=bytes+sha256+gpt independent_boot=not_run\nresult=success (scope recorded by action)\n",
            "c".repeat(64)
        );
        check_receipt(&steps, &sha, 1 << 30).unwrap();
        for bad in [
            steps.replace(&sha, &"0".repeat(64)),
            steps.replace("1073741824", "512"),
            steps.replace(&"c".repeat(64), "invalid"),
            steps.replace(
                "install_verified=bytes+sha256+gpt independent_boot=not_run",
                "negative_case=Interrupt verified=true installed=false",
            ),
            steps.replace("result=success", "result=failure"),
            format!("{steps}result=failure\n"),
        ] {
            assert!(check_receipt(&bad, &sha, 1 << 30).is_err());
        }
    }
}
