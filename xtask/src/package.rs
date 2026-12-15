//! T28 只打包本次新建的系统盘。工作目录保留诊断，成功后才对外给出 package 目录。
pub(super) mod layout;
#[cfg(test)]
mod tests;

use crate::{
    boot_image::{self, Manifest},
    build,
    config::{Context, TARGET},
    digest,
    error::{Error, Result},
    process::{self, Runner},
    vm::{self, BootSpec},
    vm_fat::{self, FatCheck},
    vm_storage, vm_workbench,
};
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path, process::Command};

pub(super) fn execute(context: &Context, runner: &mut Runner, test_boot: bool) -> Result<()> {
    let manifest = Manifest::load(&context.root)?;
    let source = Source::read(&context.root, runner)?;
    let kernel = build::kernel(context, runner, true, true, false)?;
    let disk = boot_image::create(&context.root, runner, &manifest, &kernel, "")?;
    let stage = runner.dir.join("package.partial");
    fs::create_dir(&stage)?;
    let image = stage.join("system.img");
    fs::copy(&disk, &image)?;
    layout::verify(&image, &manifest)?;
    vm_storage::compare_unchanged(&disk, &image)?;
    let hash = digest(&image, runner)?;
    runner.record("package_gpt=primary+backup esp=verified data=verified")?;
    vm_fat::tools_with_files(
        context,
        runner,
        &manifest,
        &image,
        FatCheck {
            mode: "verify",
            files: vec![],
            directories: vec![],
        },
    )?;
    if test_boot {
        let machine = vm::machine(context, runner, &manifest, true)?;
        // 借用只读同步和关机的宿主按键序列。普通内核无故障参数，也没有第二张引导盘。
        let output = vm::boot_workbench_scenario(
            runner,
            &manifest,
            &machine,
            BootSpec {
                boot_disk: &image,
                data_disk: None,
                readonly: true,
                mode: "",
            },
            vm_workbench::READ_ONLY_POWER,
        )?;
        vm_storage::validate(&output, "")?;
        verify_startup(&output)?;
        runner.record(
            "package_boot=pass single_disk=readonly fresh_vars=true workbench=ready entries=0",
        )?;
    }
    if Source::read(&context.root, runner)? != source {
        return Err(Error::new(
            "package-source",
            "commit or build inputs changed during packaging",
        ));
    }
    let kernel_hash = digest(&kernel, runner)?;
    let metadata = json!({
        "schema_version": 1,
        "version": env!("CARGO_PKG_VERSION"),
        "source": {"commit": source.commit, "dirty": source.dirty, "checksums": "sources.sha256"},
        "build": {
            "toolchain": context.toolchain, "rustc_commit": env!("T01_COMMIT_HASH"),
            "target": TARGET, "profile": "release", "kernel_sha256": kernel_hash,
            "debian_image": manifest.get("debian_image")?,
            "limine_version": manifest.get("limine_version")?,
            "efi_sha256": manifest.get("limine_efi_sha256")?,
        },
        "image": image_metadata(&manifest, &hash)?,
        "boot_test": if test_boot { "passed" } else { "not_run" },
        "boot_target": {
            "qemu_version": manifest.get("qemu_version")?, "machine": manifest.get("machine")?,
            "cpus": manifest.number("cpus")?, "memory_mib": manifest.number("memory_mib")?,
            "firmware_code_sha256": manifest.get("firmware_code_sha256")?,
            "firmware_vars_sha256": manifest.get("firmware_vars_sha256")?,
        },
    });
    publish(&stage, runner, &metadata, &source.checksums)?;
    println!("package={}", runner.dir.join("package").display());
    println!("system.img sha256={hash}");
    Ok(())
}

// 打包与离线安装共用 v1 盘面描述和清单顺序，不从外部清单拼接文件路径。
pub(super) fn image_metadata(manifest: &Manifest, hash: &str) -> Result<Value> {
    Ok(json!({
        "file": "system.img", "sha256": hash, "bytes": manifest.number("disk_bytes")?,
        "format": "raw", "partition_table": "GPT", "sector_bytes": 512,
        "esp": {"first_lba": manifest.number("esp_start")?, "last_lba": manifest.number("data_start")? - 1},
        "data": {"first_lba": manifest.number("data_start")?, "last_lba": manifest.number("last_lba")?},
    }))
}

pub(super) fn checksum_list(sha: &str, manifest_hash: &str, sources_hash: &str) -> String {
    format!("{sha}  system.img\n{manifest_hash}  manifest.json\n{sources_hash}  sources.sha256\n")
}

// 初帧的列表请求可能尚未完成，必须在发送第一条命令前看见成功的空目录。
pub(super) fn verify_startup(output: &str) -> Result<()> {
    for line in output.lines().filter(|s| s.starts_with("RR:T10:FRAME ")) {
        let frame = vm::fields(line)?;
        if vm::number(&frame, "events")? != 0 {
            break;
        }
        if vm::number(&frame, "pending")? == 0 {
            if vm::number(&frame, "list_ok")? == 1 && vm::number(&frame, "entries")? == 0 {
                return Ok(());
            }
            break;
        }
    }
    Err(Error::new(
        "package-boot",
        "workbench did not open an empty DATA root before input",
    ))
}

#[derive(PartialEq)]
struct Source {
    commit: String,
    dirty: bool,
    checksums: String,
}

impl Source {
    fn read(root: &Path, runner: &mut Runner) -> Result<Self> {
        let git =
            |args: &[&str], r: &mut Runner| r.run(Command::new("git").current_dir(root).args(args));
        let commit = git(&["rev-parse", "--verify", "HEAD"], runner)?
            .trim()
            .to_owned();
        if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::new("package-source", "invalid Git commit"));
        }
        let dirty = !git(&["status", "--porcelain=v1", "-uall"], runner)?.is_empty();
        // HEAD 只标识基线。按工作树实际字节计算，包括未暂存和未跟踪的构建输入。
        let names = git(
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                ".cargo/config.toml",
                "Cargo.toml",
                "Cargo.lock",
                "rust-toolchain.toml",
                "kernel",
                "host-runner",
                "xtask",
                "tools/boot",
            ],
            runner,
        )?;
        let mut paths = names.split_terminator('\0').collect::<Vec<_>>();
        paths.sort_unstable();
        if paths.is_empty() || paths.len() > 1024 || paths.windows(2).any(|w| w[0] == w[1]) {
            return Err(Error::new(
                "package-source",
                "unexpected build file count or duplicate path",
            ));
        }
        for name in &paths {
            let path = root.join(name);
            if name.contains(['\r', '\n', '\\'])
                || !fs::symlink_metadata(&path)?.is_file()
                || !path.canonicalize()?.starts_with(root)
            {
                return Err(Error::new(
                    "package-source",
                    "expected regular source files in checkout",
                ));
            }
        }
        let checksums = runner.run(
            Command::new("shasum")
                .current_dir(root)
                .args(["-a", "256", "--"])
                .args(&paths),
        )?;
        let files = checksums.lines().map(|line| {
            line.split_once("  ")
                .filter(|(hash, _)| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(|(_, name)| name)
        });
        if files.ne(paths.iter().copied().map(Some)) {
            return Err(Error::new(
                "package-source",
                "source checksum listing incomplete",
            ));
        }
        Ok(Self {
            commit,
            dirty,
            checksums,
        })
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn publish(stage: &Path, runner: &mut Runner, metadata: &Value, sources: &str) -> Result<()> {
    let published = runner.dir.join("package");
    match fs::symlink_metadata(&published) {
        Ok(_) => {
            return Err(Error::new(
                "package-output",
                "package directory already exists",
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let manifest = stage.join("manifest.json");
    let inputs = stage.join("sources.sha256");
    let sums = stage.join("SHA256SUMS");
    let json_error = |e: serde_json::Error| Error::new("package-manifest", e.to_string());
    let mut encoded = serde_json::to_vec_pretty(metadata).map_err(json_error)?;
    encoded.push(b'\n');
    write_new(&manifest, &encoded)?;
    write_new(&inputs, sources.as_bytes())?;
    let image_hash = metadata["image"]["sha256"]
        .as_str()
        .ok_or_else(|| Error::new("package-manifest", "missing image digest"))?;
    let expected = checksum_list(
        image_hash,
        &digest(&manifest, runner)?,
        &digest(&inputs, runner)?,
    );
    write_new(&sums, expected.as_bytes())?;
    process::reject_output_symlinks(stage)?;
    if fs::read_dir(stage)?.count() != 4
        || serde_json::from_slice::<Value>(&fs::read(&manifest)?).map_err(json_error)? != *metadata
        || fs::read_to_string(&inputs)? != sources
        || fs::read_to_string(&sums)? != expected
    {
        return Err(Error::new(
            "package-readback",
            "package metadata changed on disk",
        ));
    }
    // 严格核对清单内容后再让工具打开其中的相对路径。最后读回整个 system.img。
    runner.run(Command::new("shasum").current_dir(stage).args([
        "-a",
        "256",
        "-c",
        "SHA256SUMS",
    ]))?;
    runner.record("package_checksums=pass system.img manifest.json sources.sha256")?;
    fs::rename(stage, published)?;
    Ok(())
}
