//! T09 外部串口输入与独立期望；不调用 guest parser / renderer 生成预期。
pub(super) mod at06;
mod console;
mod validate;
use crate::{
    boot_image::{self, Manifest},
    config::Context,
    error::{Error, Result},
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage,
};
pub use console::Session;
use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::Path,
};
pub use validate::{validate, validate_default};
const CASES: [&str; 7] = [
    "t09-write",
    "t09-reopen",
    "t09-readonly",
    "t09-file-sync",
    "t09-volume-sync",
    "t09-device-flush",
    "t09-bad-fat",
];
const DIAGNOSTIC_FAILURE_CASES: [&str; 6] = [
    "t09-diagnostic-invalid-path",
    "t09-diagnostic-readonly",
    "t09-diagnostic-offline",
    "t09-diagnostic-budget",
    "t09-diagnostic-eviction",
    "t09-diagnostic-write-failure",
];
fn expected(mode: &str) -> Vec<Expected> {
    let mut files = vec![Expected {
        id: "seed",
        path: "seed.txt".into(),
        bytes: b"RadishRoot T09 seed\n".to_vec(),
    }];
    if matches!(mode, "t09-write" | "t09-reopen") {
        files.push(Expected {
            id: "note",
            path: "note one.txt".into(),
            bytes: b"hello \"quoted\"\n".to_vec(),
        });
        files.push(Expected {
            id: "unicode",
            path: "萝卜.txt".into(),
            bytes: "中文 value".as_bytes().to_vec(),
        });
    }
    if matches!(mode, "t09-volume-sync" | "t09-device-flush") {
        files.push(Expected {
            id: "failed",
            path: "failed.txt".into(),
            bytes: b"partial payload\n".to_vec(),
        });
    }
    files
}
fn tools(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    d: &Path,
    action: &str,
    mode: &str,
) -> Result<()> {
    vm_fat::tools_with_files(
        c,
        r,
        m,
        d,
        FatCheck {
            mode: action,
            files: expected(mode),
            directories: Vec::new(),
        },
    )?;
    Ok(())
}
fn diagnostic_tools(c: &Context, r: &mut Runner, m: &Manifest, d: &Path) -> Result<()> {
    let output = vm_fat::tools_with_files(
        c,
        r,
        m,
        d,
        FatCheck {
            mode: "diagnostic",
            files: Vec::new(),
            directories: Vec::new(),
        },
    )?;
    let report = fs::read(output.join("diagnostic-report.json"))?;
    let focused = fs::read(output.join("diagnostic-focused.json"))?;
    let report_text = std::str::from_utf8(&report)
        .map_err(|_| Error::new("diagnostic-json", "report is not UTF-8"))?;
    let focused_text = std::str::from_utf8(&focused)
        .map_err(|_| Error::new("diagnostic-json", "focused report is not UTF-8"))?;
    let report_json: Value = serde_json::from_slice(&report)
        .map_err(|e| Error::new("diagnostic-json", e.to_string()))?;
    let focused_json: Value = serde_json::from_slice(&focused)
        .map_err(|e| Error::new("diagnostic-json", e.to_string()))?;
    let boot = report_json["session"]["boot_id"]
        .as_str()
        .ok_or_else(|| Error::new("diagnostic-json", "missing boot id"))?;
    let required = [
        "schema",
        "session",
        "memory",
        "disks",
        "volumes",
        "operations",
        "events",
        "scope",
    ];
    if !required.iter().all(|key| report_json.get(*key).is_some())
        || report_json["schema"]["name"] != "radishroot.diagnostic"
        || report_json["schema"]["version"] != 1
        || report_json["session"]["export_operation_id"] != format!("{boot}:4")
        || report_json["operations"]["records"]
            .as_array()
            .is_none_or(|r| r.len() != 3)
        || report_text.contains("hidden-value")
    {
        return Err(Error::new("diagnostic-json", "report contract"));
    }
    if focused_json["session"]["export_operation_id"] != format!("{boot}:5")
        || focused_json["session"]["focus_operation_id"] != format!("{boot}:1")
        || focused_json["operations"]["records"]
            .as_array()
            .is_none_or(|r| r.len() != 4)
        || focused_text.contains("hidden-value")
    {
        return Err(Error::new("diagnostic-json", "focused report contract"));
    }
    r.record(&format!(
        "diagnostic_json=pass report_bytes={} focused_bytes={} utf8=true independent_json=true contents_excluded=true",
        report.len(),
        focused.len()
    ))?;
    Ok(())
}
pub(super) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    kernel: &Path,
    source: &Path,
) -> Result<()> {
    let shared = vm_storage::clone_sparse(source, r)?;
    tools(c, r, m, &shared, "prepare", "")?;
    for mode in CASES {
        let data = if matches!(mode, "t09-write" | "t09-reopen") {
            shared.clone()
        } else {
            let d = vm_storage::clone_sparse(source, r)?;
            tools(c, r, m, &d, "prepare", "")?;
            d
        };
        if mode == "t09-bad-fat" {
            let mut f = OpenOptions::new().write(true).open(&data)?;
            for sector in [0, 6] {
                f.seek(SeekFrom::Start(
                    (m.number("data_start")? + sector) * 512 + 11,
                ))?;
                f.write_all(&[0, 0])?;
            }
            f.sync_all()?;
            fs::write(
                data.parent().unwrap().join("fat-fault.txt"),
                "T09: invalid primary/backup bytes_per_sector; no repair\n",
            )?;
        }
        let readonly = matches!(mode, "t09-reopen" | "t09-readonly" | "t09-bad-fat");
        let before = vm_fat::sha(&data, r)?;
        let boot = boot_image::create(&c.root, r, m, kernel, mode)?;
        vm::boot(
            r,
            m,
            machine,
            BootSpec {
                boot_disk: &boot,
                data_disk: Some(&data),
                readonly,
                mode,
            },
        )?;
        let after = vm_fat::sha(&data, r)?;
        if readonly && before != after {
            return Err(Error::new("shell-readonly", "disk changed"));
        }
        if mode == "t09-write" && before == after {
            return Err(Error::new("shell-write", "disk unchanged"));
        }
        match mode {
            "t09-write" | "t09-reopen" | "t09-readonly" => tools(c, r, m, &data, "verify", mode)?,
            "t09-file-sync" => tools(c, r, m, &data, "observe-file", mode)?,
            "t09-volume-sync" | "t09-device-flush" => tools(c, r, m, &data, "observe", mode)?,
            _ => (),
        }
        vm_fat::outside_unchanged(source, &data, m)?;
        r.record(&format!("shell_case={mode} actual_console_input=pass independent_DATA=checked outside_DATA=unchanged readonly={readonly} disk={}",data.display()))?;
        println!("T09 {mode}: console input, typed records and independent disk checks passed");
    }
    let data = vm_storage::clone_sparse(source, r)?;
    tools(c, r, m, &data, "prepare", "")?;
    let boot = boot_image::create(&c.root, r, m, kernel, "t09-diagnostic")?;
    vm::boot(
        r,
        m,
        machine,
        BootSpec {
            boot_disk: &boot,
            data_disk: Some(&data),
            readonly: false,
            mode: "t09-diagnostic",
        },
    )?;
    diagnostic_tools(c, r, m, &data)?;
    vm_fat::outside_unchanged(source, &data, m)?;
    r.record(&format!(
        "shell_case=t09-diagnostic actual_console_input=pass independent_DATA=checked outside_DATA=unchanged readonly=false disk={}",
        data.display()
    ))?;
    println!("T09 t09-diagnostic: export JSON and independent FAT checks passed");
    Ok(())
}

pub(super) fn execute_diagnostic_failures(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    kernel: &Path,
    source: &Path,
) -> Result<()> {
    for mode in DIAGNOSTIC_FAILURE_CASES {
        let data = vm_storage::clone_sparse(source, r)?;
        tools(c, r, m, &data, "prepare", "")?;
        if mode == "t09-diagnostic-offline" {
            vm_fat::corrupt_sector_size(&data, m)?;
        }
        let before = vm_fat::sha(&data, r)?;
        let boot = boot_image::create(&c.root, r, m, kernel, mode)?;
        vm::boot(
            r,
            m,
            machine,
            BootSpec {
                boot_disk: &boot,
                data_disk: Some(&data),
                readonly: mode == "t09-diagnostic-readonly",
                mode,
            },
        )?;
        let after = vm_fat::sha(&data, r)?;
        let output = vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode: "diagnostic-failure",
                files: Vec::new(),
                directories: Vec::new(),
            },
        )?;
        validate_diagnostic_failure_disk(&output, mode)?;
        vm_fat::outside_unchanged(source, &data, m)?;
        if matches!(
            mode,
            "t09-diagnostic-invalid-path"
                | "t09-diagnostic-readonly"
                | "t09-diagnostic-offline"
                | "t09-diagnostic-budget"
                | "t09-diagnostic-eviction"
        ) && before != after
        {
            return Err(Error::new(
                "diagnostic-failure",
                "rejected export changed disk",
            ));
        }
        r.record(&format!(
            "diagnostic_failure={mode} independent_FAT=true structured_JSON=true disk={} before_sha256={before} after_sha256={after}",
            data.display()
        ))?;
        println!("A1 {mode}: diagnostic failure and independent disk evidence passed");
    }
    r.record("A1 diagnostic failure matrix complete; fixed QEMU/TCG, independent FAT/JSON evidence, no release claim")?;
    Ok(())
}

fn validate_diagnostic_failure_disk(output: &Path, mode: &str) -> Result<()> {
    let paths = fs::read_to_string(output.join("paths.txt")).unwrap_or_default();
    let path_exit =
        fs::read_to_string(output.join("paths-exit.txt")).unwrap_or_else(|_| String::from("1"));
    let fsck_exit =
        fs::read_to_string(output.join("fsck-exit.txt")).unwrap_or_else(|_| String::from("1"));
    let report_exit = fs::read_to_string(output.join("report-copy-exit.txt"))
        .unwrap_or_else(|_| String::from("1"));
    let path_count = paths.lines().filter(|line| !line.is_empty()).count();
    if mode == "t09-diagnostic-offline" {
        if path_exit.trim() == "0" || fsck_exit.trim() == "0" {
            return Err(Error::new(
                "diagnostic-fat",
                "offline disk unexpectedly verified",
            ));
        }
    } else if mode == "t09-diagnostic-write-failure" {
        if path_exit.trim() != "0"
            || fsck_exit.trim() == "0"
            || report_exit.trim() == "0"
            || path_count != 2
            || !paths.lines().any(|line| line == "::/write-failure.json")
        {
            return Err(Error::new(
                "diagnostic-fat",
                format!(
                    "write failure paths={path_count} path_exit={} fsck_exit={} report_exit={}",
                    path_exit.trim(),
                    fsck_exit.trim(),
                    report_exit.trim()
                ),
            ));
        }
    } else {
        if path_exit.trim() != "0" || fsck_exit.trim() != "0" || path_count != 1 {
            return Err(Error::new(
                "diagnostic-fat",
                format!(
                    "mode={mode} paths={path_count} path_exit={} fsck_exit={}",
                    path_exit.trim(),
                    fsck_exit.trim()
                ),
            ));
        }
    }
    if mode != "t09-diagnostic-write-failure" && report_exit.trim() == "0" {
        return Err(Error::new(
            "diagnostic-fat",
            "failed export left a report file",
        ));
    }
    Ok(())
}

pub(super) fn script(mode: &str, id: [u8; 16]) -> Result<Vec<u8>> {
    let boot = format!("{:032x}", u128::from_be_bytes(id));
    let commands = match mode {
        at06::MODE => return Ok(at06::input()),
        "t09-write" => vec![
            "helx\x1b[D\x1b[3~p\r".into(),
            "ls /data\r".into(),
            "write bad\r".into(),
            "write \"broken\r".into(),
            "write /data/../escape x\r".into(),
            "write \"note one.txt\" \"hello \\\"quoted\\\"\\n\"\r".into(),
            "write \"note one.txt\" again\r".into(),
            "cat \"note one.txt\"\r".into(),
            "operations\r".into(),
            format!("explain {boot}:3\r"),
            format!("explain {boot}:4\r"),
            "write \"萝卜.txt\" \"中文 value\"\r".into(),
            "cat \"萝卜.txt\"\r".into(),
            "ls\r".into(),
            "cat seed.txt\r".into(),
            format!(
                "explain {}:3\r",
                if id == [2; 16] {
                    "03030303030303030303030303030303"
                } else {
                    "02020202020202020202020202020202"
                }
            ),
            "hel\x1b[A\x1b[Bp\r".into(),
            "cat missing.txt\r".into(),
            "cat seed.txt\r".into(),
            "ls --next\r".into(),
        ],
        "t09-diagnostic" => vec![
            "write secret.txt hidden-value\r".into(),
            "diagnose export report.json\r".into(),
            "diagnose export report.json\r".into(),
            "diagnose export --overwrite report.json\r".into(),
            format!("diagnose export focused.json {boot}:1\r"),
            "operations\r".into(),
        ],
        "t09-diagnostic-invalid-path" => vec![
            "diagnose export ../escape.json\r".into(),
            format!("explain {boot}:1\r"),
            "operations\r".into(),
        ],
        "t09-diagnostic-readonly" => vec![
            "diagnose export readonly.json\r".into(),
            format!("explain {boot}:1\r"),
            "operations\r".into(),
        ],
        "t09-diagnostic-offline" => vec![
            "diagnose export offline.json\r".into(),
            format!("explain {boot}:1\r"),
            "operations\r".into(),
        ],
        "t09-diagnostic-write-failure" => vec![
            "diagnose export write-failure.json\r".into(),
            format!("explain {boot}:1\r"),
            "operations\r".into(),
        ],
        "t09-diagnostic-budget" => {
            vec!["diagnose export budget.json\r".into()]
        }
        "t09-diagnostic-eviction" => {
            vec![
                "diagnose export eviction.json\r".into(),
                "operations\r".into(),
            ]
        }
        "t09-reopen" => vec![
            "help\r".into(),
            "ls\r".into(),
            "cat \"note one.txt\"\r".into(),
            "cat \"萝卜.txt\"\r".into(),
            "cat seed.txt\r".into(),
            "operations\r".into(),
        ],
        "t09-readonly" => vec![
            "write denied.txt x\r".into(),
            format!("explain {boot}:1\r"),
            "cat seed.txt\r".into(),
            "operations\r".into(),
        ],
        "t09-file-sync" | "t09-volume-sync" | "t09-device-flush" => vec![
            "write failed.txt \"partial payload\\n\"\r".into(),
            format!("explain {boot}:1\r"),
            "ls\r".into(),
            "operations\r".into(),
        ],
        "t09-bad-fat" => vec![
            "ls\r".into(),
            format!("explain {boot}:1\r"),
            "ls\r".into(),
            "operations\r".into(),
        ],
        _ => return Err(Error::new("shell-case", "unknown")),
    };
    let mut bytes = Vec::new();
    for (i, c) in commands.iter().enumerate() {
        if mode == "t09-write" && i == 14 {
            bytes.extend_from_slice(b"write forbidden.txt x\xff\r");
        }
        bytes.extend_from_slice(c.as_bytes());
    }
    Ok(bytes)
}
