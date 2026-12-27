use crate::{
    error::{Error, Result},
    process::{self, Runner},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub struct Manifest(BTreeMap<String, String>);
impl Manifest {
    pub fn load(root: &Path) -> Result<Self> {
        let source = fs::read_to_string(root.join("tools/boot/manifest.tsv"))?;
        if source != include_str!("../../tools/boot/manifest.tsv") {
            return Err(Error::new(
                "boot-manifest",
                "manifest changed since xtask compilation",
            ));
        }
        let mut values = BTreeMap::new();
        for line in source
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            let (key, value) = line
                .split_once('\t')
                .ok_or_else(|| Error::new("boot-manifest", "expected TSV"))?;
            if values.insert(key.into(), value.into()).is_some() {
                return Err(Error::new("boot-manifest", "duplicate key"));
            }
        }
        let m = Self(values);
        for key in [
            "memory_mib",
            "cpus",
            "disk_bytes",
            "esp_start",
            "esp_sectors",
            "data_start",
            "last_lba",
            "boot_timeout_seconds",
        ] {
            m.number(key)?;
        }
        if m.number("disk_bytes")? != 1024 * 1024 * 1024
            || m.number("esp_start")? != 2048
            || m.number("esp_sectors")? != 262144
            || m.number("data_start")? != 264192
            || m.number("last_lba")? != 2097118
            || m.number("cpus")? != 1
            || m.number("memory_mib")? != 512
            || m.number("boot_timeout_seconds")? != 60
        {
            return Err(Error::new(
                "boot-manifest",
                "T02 authorized resource/layout boundary differs",
            ));
        }
        Ok(m)
    }
    pub fn get(&self, key: &str) -> Result<&str> {
        self.0
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| Error::new("boot-manifest", format!("missing {key}")))
    }
    pub fn number(&self, key: &str) -> Result<u64> {
        self.get(key)?
            .parse()
            .map_err(|_| Error::new("boot-manifest", format!("invalid integer {key}")))
    }
    pub fn hash(&self, runner: &mut Runner, path: &Path, key: &str) -> Result<()> {
        if !fs::symlink_metadata(path)?.is_file() {
            return Err(Error::new("boot-asset", "expected regular file"));
        }
        if crate::digest(path, runner)? != self.get(key)? {
            return Err(Error::new(
                "boot-asset-hash",
                format!("{key}: {}", path.display()),
            ));
        }
        Ok(())
    }
}

pub fn create(
    root: &Path,
    runner: &mut Runner,
    manifest: &Manifest,
    kernel: &Path,
    fault: &str,
) -> Result<PathBuf> {
    create_display(
        root,
        runner,
        manifest,
        kernel,
        fault,
        if fault == "t07-resolution" {
            "800x600x32"
        } else {
            "1024x768x32"
        },
    )
}

pub(super) fn create_display(
    root: &Path,
    runner: &mut Runner,
    manifest: &Manifest,
    kernel: &Path,
    fault: &str,
    resolution: &str,
) -> Result<PathBuf> {
    if ![
        "",
        "unsupported-protocol",
        "missing-response",
        "invalid-framebuffer",
        "panic",
        "t03-invalid-range",
        "t03-bad-capability",
        "t03-dma-timeout",
        "t04-write",
        "t04-reopen",
        "t04-primary-gpt",
        "t04-both-gpt",
        "t04-conflict-gpt",
        "t04-timeout",
        "t04-no-flush",
        "t05-write",
        "t05-reopen",
        "t05-readonly",
        "t05-file-sync",
        "t05-volume-sync",
        "t05-device-flush",
        "t05-bad-fat",
        "t06-page-fault",
        "t06-double-fault",
        "t06-alloc-failure",
        "t06-overflow",
        "t06-clock-stalled",
        "t06-invalid-input",
        "t06-timeout",
        "t06-no-hpet",
        "t07-resolution",
        "t07-input-check",
        "t07-surface-allocation",
        "t07-surface-description",
        "t07-ps2-timeout",
        "t07-corrupt-input",
        "t07-input-overflow",
        "t07-clipping",
        "t07-redraw",
        "t08-write",
        "t08-reopen",
        "t08-readonly",
        "t08-file-sync",
        "t08-volume-sync",
        "t08-device-flush",
        "t08-bad-fat",
        "t09-write",
        "t09-at06",
        "t09-diagnostic",
        "t09-diagnostic-invalid-path",
        "t09-diagnostic-readonly",
        "t09-diagnostic-offline",
        "t09-diagnostic-budget",
        "t09-diagnostic-eviction",
        "t09-diagnostic-write-failure",
        "t09-reopen",
        "t09-readonly",
        "t09-file-sync",
        "t09-volume-sync",
        "t09-device-flush",
        "t09-bad-fat",
        "t10-write",
        "t10-at06",
        "t10-at07",
        "t10-m1-measure",
        "t10-file-sync",
        "t10-pages",
        "t11-link",
        "t11-pages",
        "t11-file-sync",
        "t11-external",
        "t12-sync",
        "t12-shutdown",
        "t12-reboot",
        "t12-reopen",
        "t12-volume-fail",
        "t12-flush-fail",
        "t12-platform-fail",
        crate::vm_workbench::READ_ONLY_POWER,
        "t15-copy-fail",
        crate::vm_workbench::write_failures::WRITE_FLUSH,
        crate::vm_workbench::recovery::CHANGE_GAP,
        crate::vm_workbench::device_timeout::TIMEOUT,
        crate::vm_workbench::device_timeout::UNCONFIRMED,
    ]
    .contains(&fault)
    {
        return Err(Error::new("boot-case", "unknown fault"));
    }
    let directory = process::unique_directory(&runner.dir, "image")?;
    let inputs = directory.join("inputs");
    let output = directory.join("output");
    process::directory(&inputs)?;
    process::directory(&output)?;
    for (name, key) in [
        ("BOOTX64.EFI", "limine_efi_sha256"),
        ("LICENSE", "limine_license_sha256"),
        ("3RDPARTY.md", "limine_notices_sha256"),
    ] {
        let source = root.join("work/t02-assets").join(name);
        manifest.hash(runner, &source, key)?;
        fs::copy(source, inputs.join(name))?;
    }
    process::directory(&inputs.join("crate-licenses"))?;
    let mut licenses =
        fs::read_dir(root.join("tools/boot/licenses"))?.collect::<std::io::Result<Vec<_>>>()?;
    licenses.sort_by_key(|entry| entry.file_name());
    if licenses.is_empty() || licenses.len() > 64 {
        return Err(Error::new("licenses", "invalid license count"));
    }
    for entry in licenses {
        if !entry.file_type()?.is_file()
            || entry.path().extension().is_none_or(|s| s != "txt")
            || entry.metadata()?.len() > 128 * 1024
        {
            return Err(Error::new("licenses", "expected bounded text license"));
        }
        fs::copy(
            entry.path(),
            inputs.join("crate-licenses").join(entry.file_name()),
        )?;
    }
    fs::copy(kernel, inputs.join("kernel.elf"))?;
    fs::copy(
        root.join("tools/boot/build-disk.sh"),
        inputs.join("build-disk.sh"),
    )?;
    fs::write(
        inputs.join("limine.conf"),
        format!(
            "timeout: 0\nserial: yes\n\n/RadishRoot\n    protocol: limine\n    path: boot():/kernel.elf\n    resolution: {}\n    cmdline: {fault}\n",
            resolution
        ),
    )?;
    let name = format!(
        "radishroot-{}",
        directory.file_name().unwrap().to_string_lossy()
    );
    let image = manifest.get("debian_image")?;
    let identity = runner
        .run(Command::new("docker").args(["image", "inspect", "--format", "{{.Id}}", image]))?;
    if identity.trim() != image {
        return Err(Error::new("tool-image", "image identity mismatch"));
    }
    let mut command = Command::new("docker");
    command
        .args([
            "run",
            "--rm",
            "--pull=never",
            "--name",
            &name,
            "--network=none",
            "--cpus=1",
            "--memory=256m",
            "--pids-limit=64",
            "--security-opt=no-new-privileges",
            "--cap-drop=ALL",
            "--read-only",
            "--tmpfs",
            "/tmp:rw,noexec,nosuid,size=16m",
            "--mount",
        ])
        .arg(format!(
            "type=bind,src={},dst=/inputs,readonly",
            inputs.display()
        ))
        .arg("--mount")
        .arg(format!("type=bind,src={},dst=/output", output.display()))
        .args([image, "/bin/sh", "/inputs/build-disk.sh"]);
    for key in [
        "disk_bytes",
        "esp_start",
        "esp_sectors",
        "data_start",
        "last_lba",
    ] {
        command.arg(manifest.number(key)?.to_string());
    }
    let report = match runner.run(&mut command) {
        Ok(report) => report,
        Err(error) => {
            // Docker daemon children are not in the CLI group. Cleanup only this task's unique name.
            let cleanup = runner.run(Command::new("docker").args(["rm", "-f", &name]));
            runner.record(&format!("container_cleanup={cleanup:?}"))?;
            return Err(error);
        }
    };
    process::reject_output_symlinks(&directory)?;
    let disk = output.join("disk.raw");
    if fs::metadata(&disk)?.len() != manifest.number("disk_bytes")? {
        return Err(Error::new("disk-size", "unexpected disk size"));
    }
    let hash = crate::digest(&disk, runner)?;
    if report.lines().last() != Some(format!("{hash}  disk.raw").as_str()) {
        return Err(Error::new(
            "image-hash",
            "container and host disk.raw SHA-256 differ",
        ));
    }
    runner.vm.boot_images += 1;
    println!("image={}", disk.display());
    Ok(disk)
}
