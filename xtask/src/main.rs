mod boot_image;
mod build;
mod cli;
mod config;
mod elf;
mod error;
mod install;
mod package;
mod process;
mod prune;
mod qmp;
mod screen;
mod ui;
mod vm;
mod vm_fat;
mod vm_graphics;
mod vm_platform;
mod vm_runtime;
mod vm_service;
mod vm_shell;
mod vm_storage;
mod vm_workbench;

use cli::{Action, Options};
use config::{Context, TARGET};
use error::Result;
use process::Runner;
use std::{env, fs, path::Path, process::Command, time::Duration};

fn main() {
    let result = cli::parse(&env::args().skip(1).collect::<Vec<_>>()).and_then(execute);
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(error.exit);
    }
}
fn execute(options: Options) -> Result<()> {
    if options.action == Action::Help {
        print!("{}", cli::HELP);
        return Ok(());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .canonicalize()?;
    if let Action::Prune { keep, dry_run } = options.action {
        prune::execute(&root, keep, dry_run)?;
        return Ok(());
    }
    process::directory(&root.join("target"))?;
    let dir = process::unique_directory(&root.join("target"), "xtask")?;
    println!("run={}", dir.display());
    let mut runner = Runner::new(dir.clone(), Duration::from_secs(options.timeout))?;
    let result = perform(&root, &options, &mut runner);
    runner.record(&match &result {
        Ok(()) => "result=success (scope recorded by action)".into(),
        Err(e) => format!(
            "result=failure kind={} exit={} detail={}",
            e.kind, e.exit, e.detail
        ),
    })?;
    result
}
fn perform(root: &Path, options: &Options, runner: &mut Runner) -> Result<()> {
    let context = Context::preflight(root, runner)?;
    runner.run(
        Command::new("git")
            .current_dir(root)
            .args(["rev-parse", "HEAD"]),
    )?;
    runner.run(
        Command::new("git")
            .current_dir(root)
            .args(["status", "--porcelain=v1"]),
    )?;
    digest(root.join("Cargo.lock").as_path(), runner)?;
    let checks_dir = runner.dir.join("checks");
    process::directory(&checks_dir)?;
    match &options.action {
        Action::Check => {
            runner.run(&mut context.cargo(&["fmt", "--all", "--", "--check"]))?;
            for (package, target) in [
                ("xtask", context.host.as_str()),
                ("radishroot-host-runner", context.host.as_str()),
                ("radishroot-kernel", TARGET),
            ] {
                for command in ["check", "clippy"] {
                    let mut cmd = context.cargo(&[
                        command,
                        "--locked",
                        "--offline",
                        "-p",
                        package,
                        "--target",
                        target,
                    ]);
                    cmd.arg("--target-dir").arg(&checks_dir);
                    if package != "radishroot-kernel" {
                        cmd.arg("--all-targets");
                    } else {
                        cmd.arg("--all-features");
                    }
                    if command == "clippy" {
                        cmd.args(["--", "-D", "warnings"]);
                    }
                    runner.run(&mut cmd)?;
                }
            }
        }
        Action::TestHost => {
            let output = runner.run(
                context
                    .cargo(&[
                        "test",
                        "--locked",
                        "--offline",
                        "-p",
                        "xtask",
                        "--target",
                        &context.host,
                    ])
                    .arg("--target-dir")
                    .arg(&checks_dir),
            )?;
            print!("{output}");
            let output = runner.run(
                context
                    .cargo(&[
                        "test",
                        "--locked",
                        "--offline",
                        "-p",
                        "radishroot-host-runner",
                        "--target",
                        &context.host,
                    ])
                    .arg("--target-dir")
                    .arg(&checks_dir),
            )?;
            print!("{output}");
            let output = runner.run(
                context
                    .cargo(&[
                        "test",
                        "--locked",
                        "--offline",
                        "-p",
                        "radishroot-kernel",
                        "--lib",
                        "--target",
                        &context.host,
                    ])
                    .arg("--target-dir")
                    .arg(&checks_dir),
            )?;
            print!("{output}");
        }
        Action::Build { release, fresh } => {
            let artifact = build::kernel(&context, runner, *release, *fresh, false)?;
            for (package, target) in [
                ("xtask", context.host.as_str()),
                ("radishroot-kernel", TARGET),
            ] {
                runner.run(&mut context.cargo(&[
                    "tree",
                    "--locked",
                    "--offline",
                    "-p",
                    package,
                    "--target",
                    target,
                    "-e",
                    "normal,build,dev,features",
                ]))?;
            }
            let metadata = runner.run(&mut context.cargo(&[
                "metadata",
                "--locked",
                "--offline",
                "--format-version",
                "1",
            ]))?;
            fs::write(runner.dir.join("metadata.json"), metadata)?;
            println!("verified static ELF: {}", artifact.display());
        }
        Action::TestShellEquivalence { vm: false } => {
            vm_shell::at06::host(&context, runner)?;
        }
        Action::TestWorkbenchDiagnosticExport { vm: false } => {
            vm_workbench::diagnostic_export::host(&context, runner)?;
        }
        Action::TestWorkbenchDiagnosticFailure { vm: false } => {
            vm_workbench::diagnostic_failure::host(&context, runner)?;
        }
        Action::TestWorkbenchDiagnosticReadOnly { vm: false } => {
            vm_workbench::diagnostic_readonly::host(&context, runner)?;
        }
        Action::TestWorkbenchDiagnosticStartup { vm: false } => {
            vm_workbench::diagnostic_startup::host(&context, runner)?;
        }
        Action::TestWorkbenchDiagnosticCapacity { vm: false } => {
            vm_workbench::diagnostic_capacity::host(&context, runner)?;
        }
        Action::VerifyInstalled {
            disk,
            sha256,
            check,
        } => install::installed::verify(&context, runner, disk, sha256, *check)?,
        Action::VerifyInstall {
            package,
            sha256,
            trial,
        } => install::execute(&context, runner, package, sha256, *trial)?,
        Action::Package { test_boot } => package::execute(&context, runner, *test_boot)?,
        Action::Image
        | Action::Demo { .. }
        | Action::Run
        | Action::RunGui
        | Action::TestVm
        | Action::TestStorageVm
        | Action::TestFatVm
        | Action::TestServiceVm
        | Action::TestShellVm
        | Action::TestDiagnosticVm
        | Action::TestShellEquivalence { vm: true }
        | Action::TestWorkbenchVm
        | Action::TestWorkbenchEquivalence
        | Action::TestWorkbenchLayout
        | Action::TestWorkbenchDiagnosticExport { vm: true }
        | Action::TestWorkbenchDiagnosticFailure { vm: true }
        | Action::TestWorkbenchDiagnosticReadOnly { vm: true }
        | Action::TestWorkbenchDiagnosticStartup { vm: true }
        | Action::TestWorkbenchDiagnosticCapacity { vm: true }
        | Action::TestWorkbenchDirectories
        | Action::TestWorkbenchTransfers
        | Action::TestWorkbenchHistory
        | Action::TestWorkbenchPreviews
        | Action::TestWorkbenchQueries
        | Action::TestWorkbenchStatus
        | Action::TestWorkbenchWriteFailures
        | Action::TestWorkbenchRecovery
        | Action::TestWorkbenchDeviceTimeout
        | Action::TestWorkbenchCopyProgress
        | Action::TestWorkbenchStorageFaults
        | Action::TestPowerCycles
        | Action::TestResourceCycles
        | Action::TestInputLatency
        | Action::TestM1Measurement
        | Action::TestPowerCases(_)
        | Action::TestPowerVm
        | Action::TestLinkVm
        | Action::TestRuntimeVm
        | Action::TestGraphicsVm
        | Action::TestGraphicsCases(_) => vm::execute(&context, runner, &options.action)?,
        Action::Ui { gui, disk } => ui::execute(&context, runner, *gui, disk.as_deref())?,
        Action::Help | Action::Prune { .. } => unreachable!(),
    }
    Ok(())
}
fn digest(path: &Path, runner: &mut Runner) -> Result<String> {
    let output = runner.run(Command::new("shasum").args(["-a", "256"]).arg(path))?;
    let hash = output
        .split_whitespace()
        .next()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| {
            error::Error::new(
                "sha256",
                format!("invalid shasum output for {}", path.display()),
            )
        })?;
    runner.record(output.trim())?;
    Ok(hash.into())
}
