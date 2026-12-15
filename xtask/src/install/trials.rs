//! AT20 在已校验的本轮副本上构造单项故障。来宾始终运行原部署脚本。
use super::{BLANK, SOURCE, TARGET, live, new_target, read_log, validate_log};
use crate::{
    boot_image::Manifest,
    digest,
    error::{Error, Result},
    process::Runner,
    qmp::Client,
    vm::Machine,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::{FileExt, PermissionsExt},
    path::Path,
    process::Command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trial {
    SourceAsTarget,
    Nonempty,
    WrongSize,
    BadSource,
    Interrupt,
}

impl Trial {
    pub(crate) fn parse(name: &str) -> Result<Self> {
        match name {
            "source-as-target" => Ok(Self::SourceAsTarget),
            "nonempty" => Ok(Self::Nonempty),
            "wrong-size" => Ok(Self::WrongSize),
            "bad-source" => Ok(Self::BadSource),
            "interrupt" => Ok(Self::Interrupt),
            _ => Err(Error::usage("unknown installation failure case")),
        }
    }
}

fn fail(message: &str) -> Error {
    Error::new("install-trial", message)
}

fn flip(path: &Path, offset: u64) -> Result<()> {
    let f = fs::OpenOptions::new().read(true).write(true).open(path)?;
    let mut byte = [0];
    f.read_exact_at(&mut byte, offset)?;
    byte[0] ^= 1;
    f.write_all_at(&byte, offset)?;
    f.sync_all()?;
    Ok(())
}

pub(super) fn exercise(
    trial: Trial,
    manifest: &Manifest,
    machine: &Machine,
    runner: &mut Runner,
    sha: &str,
) -> Result<()> {
    let bytes = manifest.number("disk_bytes")?;
    let source = runner.dir.join("input/system.img");
    let capacity = if trial == Trial::WrongSize {
        bytes - 512
    } else {
        bytes
    };
    // 误选源盘时两个设备都只读，核验实际接入的同一文件，不创建无关的空白盘。
    let target = if trial == Trial::SourceAsTarget {
        source.clone()
    } else {
        let path = runner.dir.join("target.raw");
        new_target(&path, capacity)?;
        path
    };
    if trial == Trial::BadSource {
        flip(&source, bytes - 1)?;
    }
    if trial == Trial::Nonempty {
        flip(&target, bytes - 1)?;
    }
    let src = digest(&source, runner)?;
    let before = if target == source {
        src.clone()
    } else {
        digest(&target, runner)?
    };
    let valid_target = match trial {
        Trial::SourceAsTarget => before == sha,
        Trial::Nonempty | Trial::WrongSize => before != BLANK,
        Trial::BadSource | Trial::Interrupt => before == BLANK,
    };
    if !valid_target || (src != sha) != (trial == Trial::BadSource) {
        return Err(fail("unexpected initial source or target digest"));
    }
    let plan = format!(
        "trial={trial:?} source={SOURCE} sha256={src} target={TARGET} bytes={capacity} before={before} disk={}",
        target.display()
    );
    println!("{plan}");
    runner.record(&plan)?;
    live::launch(machine, manifest, runner, Some(trial))?;
    let log = read_log(runner)?;
    let after = digest(&target, runner)?;
    let same_source = if target == source {
        after == src
    } else {
        digest(&source, runner)? == src
    };
    runner.record(&format!(
        "trial={trial:?} after={after} source_unchanged={same_source}"
    ))?;
    if !same_source || validate_log(&log, sha, bytes).is_ok() {
        return Err(fail("source changed or guest incorrectly reported success"));
    }
    if trial == Trial::Interrupt {
        let receipts = log
            .lines()
            .filter_map(|line| line.strip_prefix("RR:INSTALL:"));
        if after == before || after == sha || receipts.ne(super::write_steps(sha, bytes)) {
            return Err(fail(
                "missing partial installation or unexpected completion",
            ));
        }
        verify_partial(&source, &target, bytes)?;
        // 与正式部署使用同一个排他创建操作。不得截断或接着写已有的失败盘。
        if !matches!(new_target(&target, bytes), Err(e) if e.kind() == ErrorKind::AlreadyExists)
            || digest(&target, runner)? != after
        {
            return Err(fail("interrupted disk was not preserved"));
        }
        runner.record(
            "interrupted_disk=retained prefix=matched backup_gpt=unwritten reuse=refused",
        )?;
    } else {
        if before != after {
            return Err(fail("refusal changed target"));
        }
        verify_refusal(trial, &log, sha, &src, &before, bytes)?;
    }
    runner.record(&format!(
        "negative_case={trial:?} verified=true installed=false"
    ))?;
    println!("Expected installation failure verified: {trial:?}. No installation success.");
    Ok(())
}

fn verify_refusal(
    trial: Trial,
    log: &str,
    sha: &str,
    src: &str,
    before: &str,
    bytes: u64,
) -> Result<()> {
    let mut expected = vec!["LIVE boot=ram".to_owned()];
    let (stage, proof) = match trial {
        Trial::SourceAsTarget => (
            "identity",
            format!("serial={TARGET} readonly=1 bytes={bytes}"),
        ),
        Trial::WrongSize => (
            "identity",
            format!("serial={TARGET} readonly=0 bytes={}", bytes - 512),
        ),
        Trial::BadSource | Trial::Nonempty => {
            expected.push(format!(
                "DISKS source={SOURCE} target={TARGET} bytes={bytes}"
            ));
            if trial == Trial::Nonempty {
                expected.push(format!("SOURCE sha256={sha}"));
                ("blank", format!("actual={before} expected={BLANK}"))
            } else {
                ("source", format!("actual={src} expected={sha}"))
            }
        }
        Trial::Interrupt => return Err(fail("interruption is not a refusal")),
    };
    expected.push(format!("FAIL stage={stage} writes=none code=1"));
    let records = log
        .lines()
        .filter_map(|line| line.strip_prefix("RR:INSTALL:"));
    if records.ne(expected.iter().map(String::as_str))
        || !log.lines().any(|line| line.ends_with(&proof))
        || !log
            .lines()
            .any(|line| line.ends_with("] reboot: Power down"))
    {
        return Err(fail(
            "wrong refusal stage, evidence, side effect or shutdown",
        ));
    }
    Ok(())
}

fn verify_partial(source: &Path, target: &Path, bytes: u64) -> Result<()> {
    let src = fs::File::open(source)?;
    let dst = fs::File::open(target)?;
    let mut expected = vec![0; 1024 * 1024];
    let mut actual = vec![0; expected.len()];
    src.read_exact_at(&mut expected, 0)?;
    dst.read_exact_at(&mut actual, 0)?;
    if expected != actual || actual.iter().all(|v| *v == 0) {
        return Err(fail("first MiB was not written"));
    }
    let mut last = [0; 512];
    src.read_exact_at(&mut last, bytes - 512)?;
    if &last[..8] != b"EFI PART" {
        return Err(fail("invalid source backup GPT"));
    }
    dst.read_exact_at(&mut last, bytes - 512)?;
    if last != [0; 512] {
        return Err(fail("target backup GPT was already written"));
    }
    Ok(())
}

fn writing(log: &str) -> bool {
    log.lines()
        .filter_map(|l| l.strip_prefix("RR:INSTALL:"))
        .next_back()
        == Some(format!("WRITE target={TARGET}").as_str())
}

fn written(reply: &Value) -> Result<u64> {
    let mut devices = reply
        .as_array()
        .ok_or_else(|| fail("invalid QMP block statistics"))?
        .iter()
        .filter(|v| v["device"] == "dest");
    devices
        .next()
        .filter(|_| devices.next().is_none())
        .and_then(|v| v["stats"]["wr_bytes"].as_u64())
        .ok_or_else(|| fail("expected exactly one destination write counter"))
}

pub(super) fn interrupt(runner: &mut Runner, command: &mut Command, bytes: u64) -> Result<()> {
    let dir = runner.dir.join("progress");
    fs::create_dir(&dir)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    let socket = dir.join("qmp.sock");
    let serial = runner.dir.join("install.log");
    command.args(["-qmp", "unix:progress/qmp.sock,server=on,wait=off"]);
    runner.record(&format!("install_progress_socket={}", socket.display()))?;
    let mut client = None;
    let mut observed = 0;
    let output = runner.interrupt_vm(command, &serial, &mut || {
        if !serial.exists() || !writing(&crate::vm_graphics::read_serial(&serial)?) {
            return Ok(false);
        }
        let client = match client.as_mut() {
            Some(client) => client,
            None => client.insert(Client::connect(&socket, &dir.join("qmp.jsonl"))?),
        };
        observed = written(&client.execute("query-blockstats", json!({}))?)?;
        Ok((1024 * 1024..bytes).contains(&observed))
    });
    drop(client);
    if socket.exists() {
        fs::remove_file(&socket)?;
    }
    runner.record(&format!(
        "install_progress_socket_removed=true observed_written={observed} capacity={bytes}"
    ))?;
    output?;
    if !(1024 * 1024..bytes).contains(&observed) {
        return Err(fail("no partial destination write observed"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_specific_to_the_writable_destination() {
        let source = json!({"device":"source","stats":{"wr_bytes":4000}});
        let dest = json!({"device":"dest","stats":{"wr_bytes":1234}});
        assert_eq!(written(&json!([source, dest])).unwrap(), 1234);
        for bad in [
            json!([source]),
            json!([dest, dest]),
            json!([{"device":"dest","stats":{"wr_bytes":-1}}]),
            json!([{"device":"dest","stats":{"rd_bytes":1}}]),
        ] {
            assert!(written(&bad).is_err());
        }
        let write = "RR:INSTALL:WRITE target=RR-T29-TARGET\r\n";
        assert!(writing(write));
        assert!(!writing(&write.replace("TARGET", "SOURCE")));
        for end in ["FLUSH", "READBACK sha256=bad", "FAIL stage=write"] {
            assert!(!writing(&format!("{write}RR:INSTALL:{end}\n")));
        }
    }

    #[test]
    fn reject_evidence_requires_exact_prewrite_stage_and_unmodified_target() {
        let log = "RR:INSTALL:LIVE boot=ram\ndevice=/dev/vdb serial=RR-T29-TARGET readonly=1 bytes=1073741824\nRR:INSTALL:FAIL stage=identity writes=none code=1\n[ 1.001] reboot: Power down\n";
        let check = |log: &str| verify_refusal(Trial::SourceAsTarget, log, "", "", "", 1 << 30);
        check(log).unwrap();
        for s in [
            log.replace("identity", "write"),
            log.replace("none", "possible"),
            log.replace("readonly=1", "readonly=0"),
            log.replace("Power down", "panic"),
            log.replace(
                "RR:INSTALL:FAIL",
                "RR:INSTALL:WRITE target=RR-T29-TARGET\nRR:INSTALL:FAIL",
            ),
        ] {
            assert!(check(&s).is_err());
        }
        assert!(verify_refusal(Trial::WrongSize, log, "", "", "", 1 << 30).is_err());
    }

    #[test]
    fn mismatched_source_must_be_rejected_before_blank_or_write() {
        let log = "RR:INSTALL:LIVE boot=ram\nRR:INSTALL:DISKS source=RR-T29-SOURCE target=RR-T29-TARGET bytes=1073741824\ndigest mismatch device=/dev/vda actual=wrong expected=trusted\nRR:INSTALL:FAIL stage=source writes=none code=1\n[ 1.001] reboot: Power down\n";
        let check =
            |log: &str| verify_refusal(Trial::BadSource, log, "trusted", "wrong", BLANK, 1 << 30);
        check(log).unwrap();
        assert!(check(&log.replace("actual=wrong", "actual=trusted")).is_err());
        assert!(check(&log.replace("stage=source", "stage=blank")).is_err());
        assert!(
            check(&log.replace(
                "RR:INSTALL:FAIL",
                "RR:INSTALL:BLANK sha256=x\nRR:INSTALL:FAIL"
            ))
            .is_err()
        );
    }
}
