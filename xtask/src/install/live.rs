//! Use the locked Alpine kernel and initramfs without mounting the ISO or modifying its files.
use super::{BLANK, SOURCE, TARGET, Trial, trials};
use crate::{
    boot_image::Manifest,
    digest,
    error::{Error, Result},
    process::Runner,
    vm::{self, Machine},
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::Duration,
};

pub(super) fn prepare(
    root: &Path,
    manifest: &Manifest,
    sha: &str,
    runner: &mut Runner,
) -> Result<()> {
    let dir = runner.dir.clone();
    let name = manifest
        .get("live_url")?
        .rsplit('/')
        .next()
        .filter(|s| s.starts_with("alpine-virt-") && s.ends_with("-x86_64.iso"))
        .ok_or_else(|| Error::new("install-live", "invalid Alpine ISO name"))?;
    let iso = root.join("work/t29-live").join(name);
    if iso.canonicalize()? != iso {
        return Err(Error::new(
            "install-live",
            "expected a local ISO, not a symlink",
        ));
    }
    manifest.hash(runner, &iso, "live_iso_sha256")?;
    runner.run(
        Command::new("tar")
            .current_dir(&dir)
            .arg("-xf")
            .arg(&iso)
            .args(["boot/vmlinuz-virt", "boot/initramfs-virt"]),
    )?;
    let kernel = dir.join("boot/vmlinuz-virt");
    let ram = dir.join("boot/initramfs-virt");
    manifest.hash(runner, &kernel, "live_kernel_sha256")?;
    manifest.hash(runner, &ram, "live_initramfs_sha256")?;
    let init = dir.join("rr-init");
    fs::write(&init, include_bytes!("../../../tools/boot/live-init.sh"))?;
    fs::set_permissions(&init, fs::Permissions::from_mode(0o755))?;
    digest(&init, runner)?;
    let bytes = manifest.number("disk_bytes")?;
    fs::write(
        dir.join("rr-plan"),
        format!("{SOURCE} {TARGET} {bytes} {sha} {BLANK}\n"),
    )?;
    // Linux accepts a 4-byte-aligned newc supplement after the original gzip member.
    runner.run(Command::new("tar").current_dir(&dir).args([
        "--format=newc",
        "--uid",
        "0",
        "--gid",
        "0",
        "-cf",
        "deploy.cpio",
        "rr-init",
        "rr-plan",
    ]))?;
    let combined = dir.join("live.initrd");
    let mut out = fs::File::create_new(&combined)?;
    let length = io::copy(&mut fs::File::open(ram)?, &mut out)?;
    out.write_all(&[0; 3][..((4 - length % 4) % 4) as usize])?;
    io::copy(&mut fs::File::open(dir.join("deploy.cpio"))?, &mut out)?;
    out.sync_all()?;
    digest(&combined, runner)?;
    Ok(())
}

pub(super) fn launch(
    machine: &Machine,
    manifest: &Manifest,
    runner: &mut Runner,
    trial: Option<Trial>,
) -> Result<()> {
    let dir = runner.dir.clone();
    let vars = dir.join("vars.fd");
    fs::copy(&machine.vars, &vars)?;
    manifest.hash(runner, &vars, "firmware_vars_sha256")?;
    // All block filenames are fixed relative to this new run. No user path is a QEMU option.
    let mut command = Command::new(&machine.qemu);
    command.current_dir(&dir);
    vm::platform(&mut command, manifest, false, true)?;
    command.args([
        "-serial",
        "file:install.log",
        "-kernel",
        "boot/vmlinuz-virt",
        "-initrd",
        "live.initrd",
        "-append",
        "console=ttyS0,115200 rdinit=/rr-init panic=1 quiet",
        "-drive",
        &format!(
            "if=pflash,format=raw,unit=0,readonly=on,file={}",
            machine.code.display()
        ),
        "-drive",
        "if=pflash,format=raw,unit=1,file=vars.fd",
        "-drive",
        "if=none,id=source,format=raw,readonly=on,file=input/system.img",
        "-device",
        &format!("virtio-blk-pci,drive=source,serial={SOURCE}"),
        "-drive",
        if trial == Some(Trial::SourceAsTarget) {
            // 误选同一源文件作为第二个设备时，两处均强制只读。
            "if=none,id=dest,format=raw,readonly=on,file=input/system.img"
        } else {
            "if=none,id=dest,format=raw,cache=writeback,file=target.raw"
        },
        "-device",
        &format!("virtio-blk-pci,drive=dest,serial={TARGET}"),
    ]);
    let timeout = runner.timeout;
    runner.timeout = timeout.min(Duration::from_secs(600));
    let result = if trial == Some(Trial::Interrupt) {
        trials::interrupt(runner, &mut command, manifest.number("disk_bytes")?)
    } else {
        runner.run(&mut command).map(|_| ())
    };
    runner.timeout = timeout;
    result
}
