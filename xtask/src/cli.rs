use crate::error::{Error, Result};

pub const HELP: &str = "cargo +<project channel> xtask check | build --profile dev|release [--fresh]
test --host [--shell-equivalence | --workbench-diagnostic-export |
             --workbench-diagnostic-failure | --workbench-diagnostic-readonly |
             --workbench-diagnostic-startup | --workbench-diagnostic-capacity]
  A2 host replay uses synthetic data without starting QEMU.
Optional: --timeout-secs 1..3600 (default 120 per child, 600 for verify-install).
Outputs: target/xtask-*/ except help and prune. Exit: 0 success, 1 failure, 2 usage, 124 timeout.

prune [--keep N] [--dry-run]  DELETES old target/xtask-* directories unless --dry-run is set.
  Preview first with --dry-run. Check for active runs and preserve required evidence before deletion.
  Keeps the newest N by directory modification time (default 5, range 0..1000).
  Also keeps full run names found in readable UTF-8 .md, .txt, .json, .log, .sh or .py files
  under docs/ or evidence/ (symlinks skipped). HTML and target/acceptance-* reports are not scanned.

package [--test-boot]  Build and verify a 1 GiB system.img and checksums in target/xtask-*/package/.
  Optional headless QEMU boot uses fresh UEFI variables (60s maximum).
verify-install --package DIR --sha256 HEX  Verify a T28 package and install offline to a NEW
  dedicated 1 GiB QEMU disk (600s maximum). Supply the independently trusted system.img SHA-256.
  No target paths accepted. Optional --case source-as-target|nonempty|wrong-size|bad-source|interrupt
  checks the specified failure on new fixtures only.
verify-install --installed RUN/target.raw --sha256 HEX [--power-cycles]  Boot verified installation
  copies only. Default: workbench, shutdown, restart and copy failure.
  --power-cycles runs 20 single-disk shutdown cycles, then interrupts an active copy on a separate
  clone (AT21, 60s maximum per boot).

image | demo | run --serial | test --vm [one group below] (headless UEFI)
  --storage-only | --fat-only | --service-only | --shell-only | --diagnostic-failures
  --shell-equivalence | --workbench-only | --workbench-equivalence | --workbench-layout
  --workbench-diagnostic-export (A2: writable DATA clone, guest shutdown, independent FAT/JSON)
  --workbench-diagnostic-failure (A2: FileSync fault, blocked shutdown, host stop, offline FAT check)
  --workbench-diagnostic-readonly (A2: input checks, read-only DATA clone, guest shutdown)
  --workbench-diagnostic-startup (A2: unavailable volume and mount failure, blocked shutdown, host stop)
  --workbench-diagnostic-capacity (A2: operation history, snapshot limit, UART preload, guest shutdown)
  --workbench-directories | --workbench-transfers | --workbench-previews | --workbench-history
  --workbench-queries | --workbench-status | --workbench-write-failures | --workbench-recovery
  --workbench-device-timeout | --workbench-copy-progress | --workbench-storage-faults
  --workbench-resource-cycles | --workbench-input-latency | --m1-measure | --link-only
  --power-only | --power-cycles | --power-cases CASE,... | --runtime-only | --graphics-only
  --graphics-cases CASE,...
demo --gui (manual Cocoa, capped at 600 seconds per boot).
ui --host [--disk IMAGE] [--gui] | run --gui (bounded native windows).
";

#[derive(Debug, PartialEq)]
pub enum Action {
    Help,
    Check,
    Build {
        release: bool,
        fresh: bool,
    },
    TestHost,
    Image,
    VerifyInstalled {
        check: crate::install::installed::Check,
        disk: std::path::PathBuf,
        sha256: String,
    },
    VerifyInstall {
        trial: Option<crate::install::Trial>,
        package: std::path::PathBuf,
        sha256: String,
    },
    Package {
        test_boot: bool,
    },
    Demo {
        gui: bool,
    },
    Run,
    RunGui,
    TestVm,
    TestStorageVm,
    TestFatVm,
    TestServiceVm,
    TestShellVm,
    TestDiagnosticVm,
    TestShellEquivalence {
        vm: bool,
    },
    TestWorkbenchVm,
    TestWorkbenchEquivalence,
    TestWorkbenchLayout,
    TestWorkbenchDiagnosticExport {
        vm: bool,
    },
    TestWorkbenchDiagnosticFailure {
        vm: bool,
    },
    TestWorkbenchDiagnosticReadOnly {
        vm: bool,
    },
    TestWorkbenchDiagnosticStartup {
        vm: bool,
    },
    TestWorkbenchDiagnosticCapacity {
        vm: bool,
    },
    TestWorkbenchDirectories,
    TestWorkbenchTransfers,
    TestWorkbenchPreviews,
    TestWorkbenchHistory,
    TestWorkbenchQueries,
    TestWorkbenchStatus,
    TestWorkbenchWriteFailures,
    TestWorkbenchRecovery,
    TestWorkbenchDeviceTimeout,
    TestWorkbenchCopyProgress,
    TestWorkbenchStorageFaults,
    TestM1Measurement,
    TestResourceCycles,
    TestPowerCycles,
    TestInputLatency,
    TestLinkVm,
    TestPowerVm,
    TestPowerCases(Vec<&'static str>),
    TestRuntimeVm,
    TestGraphicsVm,
    TestGraphicsCases(Vec<&'static str>),
    Ui {
        gui: bool,
        disk: Option<std::path::PathBuf>,
    },
    Prune {
        keep: usize,
        dry_run: bool,
    },
}
#[derive(Debug)]
pub struct Options {
    pub action: Action,
    pub timeout: u64,
}

fn select_cases(selected: &str, allowed: &[&'static str]) -> Result<Vec<&'static str>> {
    let mut cases = Vec::new();
    for value in selected.split(',') {
        let case = allowed
            .iter()
            .copied()
            .find(|case| *case == value)
            .ok_or_else(|| Error::usage("unknown selected VM case"))?;
        if cases.contains(&case) {
            return Err(Error::usage("duplicate selected VM case"));
        }
        cases.push(case);
    }
    Ok(cases)
}
pub fn parse(args: &[String]) -> Result<Options> {
    let mut args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let mut timeout = if args.first() == Some(&"verify-install") {
        600
    } else {
        120
    };
    if let Some(i) = args.iter().position(|a| *a == "--timeout-secs") {
        timeout = args
            .get(i + 1)
            .and_then(|s| s.parse().ok())
            .filter(|n| (1..=3600).contains(n))
            .ok_or_else(|| Error::usage("--timeout-secs requires 1..3600"))?;
        args.drain(i..=i + 1);
    }
    let action = match args.as_slice() {
        [] | ["help"] | ["--help"] => Action::Help,
        ["check"] => Action::Check,
        ["test", "--host"] => Action::TestHost,
        ["image"] => Action::Image,
        [
            "verify-install",
            kind @ ("--installed" | "--package"),
            dir,
            "--sha256",
            sha,
            options @ ..,
        ] if !dir.is_empty()
            && sha.len() == 64
            && sha
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) =>
        {
            if *kind == "--installed" {
                use crate::install::installed::Check;
                let check = match options {
                    [] => Check::Workbench,
                    ["--power-cycles"] => Check::PowerCycles,
                    _ => {
                        return Err(Error::usage(
                            "--installed accepts only optional --power-cycles",
                        ));
                    }
                };
                Action::VerifyInstalled {
                    check,
                    disk: dir.into(),
                    sha256: (*sha).into(),
                }
            } else {
                let trial = match options {
                    [] => None,
                    ["--case", name] => Some(crate::install::Trial::parse(name)?),
                    _ => return Err(Error::usage("invalid install options")),
                };
                Action::VerifyInstall {
                    trial,
                    package: dir.into(),
                    sha256: (*sha).into(),
                }
            }
        }
        ["package"] | ["package", "--test-boot"] => Action::Package {
            test_boot: args.len() == 2,
        },
        ["demo"] | ["demo", "--gui"] => Action::Demo {
            gui: args.len() == 2,
        },
        ["run", "--serial"] => Action::Run,
        ["run", "--gui"] => Action::RunGui,
        ["test", "--vm"] => Action::TestVm,
        ["test", "--vm", "--storage-only"] => Action::TestStorageVm,
        ["test", "--vm", "--fat-only"] => Action::TestFatVm,
        ["test", "--vm", "--service-only"] => Action::TestServiceVm,
        ["test", "--vm", "--shell-only"] => Action::TestShellVm,
        ["test", "--vm", "--diagnostic-failures"] => Action::TestDiagnosticVm,
        ["test", target @ ("--host" | "--vm"), "--shell-equivalence"] => {
            Action::TestShellEquivalence {
                vm: *target == "--vm",
            }
        }
        ["test", "--vm", "--workbench-only"] => Action::TestWorkbenchVm,
        ["test", "--vm", "--workbench-equivalence"] => Action::TestWorkbenchEquivalence,
        ["test", "--vm", "--workbench-layout"] => Action::TestWorkbenchLayout,
        [
            "test",
            target @ ("--host" | "--vm"),
            "--workbench-diagnostic-export",
        ] => Action::TestWorkbenchDiagnosticExport {
            vm: *target == "--vm",
        },
        [
            "test",
            target @ ("--host" | "--vm"),
            "--workbench-diagnostic-failure",
        ] => Action::TestWorkbenchDiagnosticFailure {
            vm: *target == "--vm",
        },
        [
            "test",
            target @ ("--host" | "--vm"),
            "--workbench-diagnostic-readonly",
        ] => Action::TestWorkbenchDiagnosticReadOnly {
            vm: *target == "--vm",
        },
        [
            "test",
            target @ ("--host" | "--vm"),
            "--workbench-diagnostic-startup",
        ] => Action::TestWorkbenchDiagnosticStartup {
            vm: *target == "--vm",
        },
        [
            "test",
            target @ ("--host" | "--vm"),
            "--workbench-diagnostic-capacity",
        ] => Action::TestWorkbenchDiagnosticCapacity {
            vm: *target == "--vm",
        },
        ["test", "--vm", "--workbench-directories"] => Action::TestWorkbenchDirectories,
        ["test", "--vm", "--workbench-transfers"] => Action::TestWorkbenchTransfers,
        ["test", "--vm", "--workbench-previews"] => Action::TestWorkbenchPreviews,
        ["test", "--vm", "--workbench-history"] => Action::TestWorkbenchHistory,
        ["test", "--vm", "--workbench-queries"] => Action::TestWorkbenchQueries,
        ["test", "--vm", "--workbench-status"] => Action::TestWorkbenchStatus,
        ["test", "--vm", "--workbench-write-failures"] => Action::TestWorkbenchWriteFailures,
        ["test", "--vm", "--workbench-recovery"] => Action::TestWorkbenchRecovery,
        ["test", "--vm", "--workbench-device-timeout"] => Action::TestWorkbenchDeviceTimeout,
        ["test", "--vm", "--workbench-copy-progress"] => Action::TestWorkbenchCopyProgress,
        ["test", "--vm", "--workbench-storage-faults"] => Action::TestWorkbenchStorageFaults,
        ["test", "--vm", "--power-cycles"] => Action::TestPowerCycles,
        ["test", "--vm", "--workbench-resource-cycles"] => Action::TestResourceCycles,
        ["test", "--vm", "--workbench-input-latency"] => Action::TestInputLatency,
        ["test", "--vm", "--m1-measure"] => Action::TestM1Measurement,
        ["test", "--vm", "--link-only"] => Action::TestLinkVm,
        ["test", "--vm", "--power-only"] => Action::TestPowerVm,
        ["test", "--vm", "--power-cases", selected] => {
            Action::TestPowerCases(select_cases(selected, &crate::vm_workbench::POWER_CASES)?)
        }
        ["test", "--vm", "--runtime-only"] => Action::TestRuntimeVm,
        ["test", "--vm", "--graphics-only"] => Action::TestGraphicsVm,
        ["test", "--vm", "--graphics-cases", selected] => {
            Action::TestGraphicsCases(select_cases(selected, crate::vm_graphics::CASES)?)
        }
        ["ui", "--host"] => Action::Ui {
            gui: false,
            disk: None,
        },
        ["ui", "--host", "--gui"] => Action::Ui {
            gui: true,
            disk: None,
        },
        ["ui", "--host", "--disk", path] => Action::Ui {
            gui: false,
            disk: Some((*path).into()),
        },
        ["ui", "--host", "--disk", path, "--gui"] => Action::Ui {
            gui: true,
            disk: Some((*path).into()),
        },
        ["build", "--profile", profile] | ["build", "--profile", profile, "--fresh"]
            if ["dev", "release"].contains(profile) =>
        {
            Action::Build {
                release: *profile == "release",
                fresh: args.len() == 4,
            }
        }
        ["prune", rest @ ..] => {
            let mut keep = 5usize;
            let mut dry_run = false;
            let mut seen_keep = false;
            let mut i = 0;
            while i < rest.len() {
                match rest[i] {
                    "--dry-run" if !dry_run => {
                        dry_run = true;
                        i += 1;
                    }
                    "--keep" if !seen_keep => {
                        let Some(val) = rest.get(i + 1) else {
                            return Err(Error::usage("--keep requires 0..=1000"));
                        };
                        keep = val
                            .parse::<usize>()
                            .ok()
                            .filter(|n| *n <= 1000)
                            .ok_or_else(|| Error::usage("--keep requires 0..=1000"))?;
                        seen_keep = true;
                        i += 2;
                    }
                    _ => return Err(Error::usage("prune accepts [--keep N] [--dry-run]")),
                }
            }
            Action::Prune { keep, dry_run }
        }
        _ => {
            return Err(Error::usage(
                "expected check | build --profile dev|release [--fresh] | test --host | image | package [--test-boot] | verify-install (--package DIR | --installed RUN/target.raw) --sha256 HEX | demo [--gui] | prune [--keep N] [--dry-run] | help",
            ));
        }
    };
    Ok(Options { action, timeout })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    #[test]
    fn diagnostic_export_requires_an_explicit_host_or_vm_group() {
        check_diagnostic_group("--workbench-diagnostic-export", |vm| {
            Action::TestWorkbenchDiagnosticExport { vm }
        });
    }
    #[test]
    fn diagnostic_failure_requires_an_explicit_host_or_vm_group() {
        check_diagnostic_group("--workbench-diagnostic-failure", |vm| {
            Action::TestWorkbenchDiagnosticFailure { vm }
        });
    }
    #[test]
    fn diagnostic_readonly_requires_an_explicit_host_or_vm_group() {
        check_diagnostic_group("--workbench-diagnostic-readonly", |vm| {
            Action::TestWorkbenchDiagnosticReadOnly { vm }
        });
    }
    #[test]
    fn diagnostic_startup_requires_an_explicit_host_or_vm_group() {
        check_diagnostic_group("--workbench-diagnostic-startup", |vm| {
            Action::TestWorkbenchDiagnosticStartup { vm }
        });
    }
    #[test]
    fn diagnostic_capacity_requires_an_explicit_host_or_vm_group() {
        check_diagnostic_group("--workbench-diagnostic-capacity", |vm| {
            Action::TestWorkbenchDiagnosticCapacity { vm }
        });
        assert_eq!(
            parse(&args("test --vm --workbench-history"))
                .unwrap()
                .action,
            Action::TestWorkbenchHistory
        );
    }
    fn check_diagnostic_group(group: &str, expected: impl Fn(bool) -> Action) {
        let (host_help, vm_help) = HELP.split_once("test --vm").unwrap();
        assert!(host_help.contains(group) && vm_help.contains(group));
        for (target, vm) in [("--host", false), ("--vm", true)] {
            let command = format!("test {target} {group}");
            let selected = parse(&args(&format!("{command} --timeout-secs 60"))).unwrap();
            assert_eq!(selected.action, expected(vm));
            assert_eq!(selected.timeout, 60);
            for extra in [
                "--workbench-diagnostic-export",
                "--workbench-diagnostic-failure",
                "--workbench-diagnostic-readonly",
                "--workbench-diagnostic-startup",
                "--workbench-diagnostic-capacity",
                "--workbench-history",
                "--workbench-storage-faults",
                "--workbench-write-failures",
                "--diagnostic-failures",
                "--shell-equivalence",
                "--workbench-layout",
                "--gui",
                "--disk existing.raw",
            ] {
                let invalid = format!("{command} {extra}");
                assert_eq!(parse(&args(&invalid)).unwrap_err().exit, 2, "{invalid}");
            }
        }
        assert_eq!(
            parse(&args("test --host")).unwrap().action,
            Action::TestHost
        );
        assert_eq!(parse(&args("test --vm")).unwrap().action, Action::TestVm);
        assert_eq!(
            parse(&args("test --vm --diagnostic-failures"))
                .unwrap()
                .action,
            Action::TestDiagnosticVm
        );
        for invalid in [
            format!("test {group}"),
            format!("test --host --vm {group}"),
            format!("test --vm --host {group}"),
            format!("test --vm --diagnostic-failures {group}"),
            format!("test --vm --workbench-history {group}"),
        ] {
            assert_eq!(parse(&args(&invalid)).unwrap_err().exit, 2, "{invalid}");
        }
    }
    #[test]
    fn install_requires_a_trusted_digest_and_has_no_destination_option() {
        let sha = "f".repeat(64);
        let command = format!("verify-install --package target/xtask-1-2-3/package --sha256 {sha}");
        let install = parse(&args(&command)).unwrap();
        assert_eq!(install.timeout, 600);
        assert_eq!(
            install.action,
            Action::VerifyInstall {
                trial: None,
                package: "target/xtask-1-2-3/package".into(),
                sha256: sha.clone()
            }
        );
        for bad in [
            "verify-install".to_string(),
            "verify-install --package package".to_string(),
            command.replace(&sha, "fff"),
            command.replace(&sha, &"g".repeat(64)),
            format!("{command} --target disk.raw"),
            format!("{command} --disk /dev/invalid"),
            format!("{command} --sha256 {sha}"),
        ] {
            assert_eq!(parse(&args(&bad)).unwrap_err().exit, 2);
        }
    }

    #[test]
    fn installed_boot_and_failure_trials_cannot_select_a_write_path() {
        let sha = "1".repeat(64);
        let boot =
            format!("verify-install --installed target/xtask-1-2-3/target.raw --sha256 {sha}");
        let package = format!("verify-install --package target/xtask-1-2-3/package --sha256 {sha}");
        assert!(matches!(
            parse(&args(&boot)).unwrap().action,
            Action::VerifyInstalled { .. }
        ));
        for case in [
            "source-as-target",
            "nonempty",
            "wrong-size",
            "bad-source",
            "interrupt",
        ] {
            let s = format!("{package} --case {case}");
            assert!(matches!(
                parse(&args(&s)).unwrap().action,
                Action::VerifyInstall { trial: Some(_), .. }
            ));
            for bad in [
                format!("{boot} --case {case}"),
                format!("{s} --case {case}"),
                format!("{s} --target target.raw"),
            ] {
                assert_eq!(parse(&args(&bad)).unwrap_err().exit, 2);
            }
        }
        assert_eq!(
            parse(&args(&format!("{package} --case other")))
                .unwrap_err()
                .exit,
            2
        );
    }

    #[test]
    fn installed_cycles_require_explicit_selection_and_a_verified_disk_input() {
        use crate::install::installed::Check;
        let sha = "f".repeat(64);
        let disk = "target/xtask-1-2-3/target.raw";
        let base = format!("verify-install --installed {disk} --sha256 {sha}");
        for (suffix, check) in [
            ("", Check::Workbench),
            (" --power-cycles", Check::PowerCycles),
        ] {
            let options = parse(&args(&format!("{base}{suffix} --timeout-secs 60"))).unwrap();
            assert_eq!(options.timeout, 60);
            assert_eq!(
                options.action,
                Action::VerifyInstalled {
                    disk: disk.into(),
                    sha256: sha.clone(),
                    check
                }
            );
        }
        for bad in [
            format!("verify-install --installed {disk} --power-cycles"),
            format!("verify-install --package pkg --sha256 {sha} --power-cycles"),
            format!("{base} --power-cycles --power-cycles"),
            format!("{base} --power-cycles --case interrupt"),
            format!("{base} --power-cycles --target disk.raw"),
            format!("{base} --power-cycles 1"),
        ] {
            assert_eq!(parse(&args(&bad)).unwrap_err().exit, 2);
        }
    }

    #[test]
    fn arguments_are_explicit() {
        assert_eq!(
            parse(&args("package")).unwrap().action,
            Action::Package { test_boot: false }
        );
        assert_eq!(
            parse(&args("package --test-boot --timeout-secs 60"))
                .unwrap()
                .action,
            Action::Package { test_boot: true }
        );
        assert_eq!(
            parse(&args("demo")).unwrap().action,
            Action::Demo { gui: false }
        );
        let manual = parse(&args("demo --gui --timeout-secs 300")).unwrap();
        assert_eq!(manual.action, Action::Demo { gui: true });
        assert_eq!(manual.timeout, 300);
        assert_eq!(
            parse(&args("test --vm --runtime-only")).unwrap().action,
            Action::TestRuntimeVm
        );
        assert_eq!(
            parse(&args("test --vm --fat-only")).unwrap().action,
            Action::TestFatVm
        );
        assert_eq!(
            parse(&args("test --vm --storage-only")).unwrap().action,
            Action::TestStorageVm
        );
        assert_eq!(
            parse(&args("build --profile release --fresh"))
                .unwrap()
                .action,
            Action::Build {
                release: true,
                fresh: true
            }
        );
        assert_eq!(
            parse(&args("test --host --timeout-secs 3"))
                .unwrap()
                .timeout,
            3
        );
        for s in [
            "package --output disk.raw",
            "package --test-boot --test-boot",
            "package --disk /dev/invalid",
            "package --timeout-secs 0",
            "image --test-boot",
            "run",
            "demo --gui --gui",
            "test --vm --power-cases unknown",
            "test --vm --power-cases t12-reopen",
            "test --vm --power-cases t12-sync,t12-sync",
            "test --vm --graphics-cases unknown",
            "test --vm --graphics-cases t07-redraw,t07-redraw",
            "test --vm --runtime-only --fat-only",
            "test --vm --runtime-only --storage-only",
            "build",
            "build --profile test",
            "test",
            "check extra",
            "check --timeout-secs 0",
            "check --timeout-secs 3601",
            "check --timeout-secs",
            "check --timeout-secs 2 --timeout-secs 3",
        ] {
            assert_eq!(parse(&args(s)).unwrap_err().exit, 2, "{s}");
        }
        assert_eq!(
            parse(&args("test --vm --power-cases t12-shutdown,t12-flush-fail"))
                .unwrap()
                .action,
            Action::TestPowerCases(vec!["t12-shutdown", "t12-flush-fail"])
        );
        assert_eq!(
            parse(&[
                "test".into(),
                "--vm".into(),
                "--power-cases".into(),
                String::new()
            ])
            .unwrap_err()
            .exit,
            2
        );
        assert_eq!(
            parse(&args("prune")).unwrap().action,
            Action::Prune {
                keep: 5,
                dry_run: false
            }
        );
        assert_eq!(
            parse(&args("prune --keep 3 --dry-run")).unwrap().action,
            Action::Prune {
                keep: 3,
                dry_run: true
            }
        );
        for bad in [
            "prune --keep",
            "prune --keep 1001",
            "prune --dry-run --dry-run",
            "prune --keep 1 --keep 2",
        ] {
            assert_eq!(parse(&args(bad)).unwrap_err().exit, 2, "{bad}");
        }
    }
}
