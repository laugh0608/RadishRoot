//! AT21 在同一 DATA 上逐轮核对正常关机，把中断观察留在独立副本。
use super::{
    Session, bad, boot_id, cases, copy_progress, fields, json_lines, last_frame, number, power,
};
use crate::{
    boot_image::Manifest,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage,
};
use std::{collections::BTreeSet, fs, path::Path};

pub(crate) const NORMAL: &str = "at21-shutdown";
pub(crate) const INTERRUPT: &str = "at21-interrupt";
const SOURCE_BYTES: usize = 2 * 1024 * 1024 + 17;
const COPY: &str = "cp source.bin replace.bin\r";
const CYCLES: usize = 20;

pub(super) fn is_case(mode: &str) -> bool {
    matches!(mode, NORMAL | INTERRUPT)
}

fn fixture(marker: &str) -> Vec<Expected> {
    let mut files = copy_progress::fixture(SOURCE_BYTES, false);
    files.push(Expected {
        id: "marker",
        path: "cycle.txt".into(),
        bytes: marker.as_bytes().to_vec(),
    });
    files
}

fn commands(id: &str) -> String {
    format!("cat cycle.txt\rwrite --overwrite cycle.txt {id}\rshutdown\r")
}

fn active_copy(frame: &str) -> Result<Option<u64>> {
    let f = fields(frame)?;
    let bytes = number(&f, "copy_bytes")?;
    Ok((number(&f, "copy_operation")? == 3
        && (1..SOURCE_BYTES as u64).contains(&bytes)
        && number(&f, "list_generation")? == 0)
        .then_some(bytes))
}

impl Session {
    pub(super) fn power_cycle_poll(&mut self, serial: &str) -> Result<bool> {
        if self.power_done {
            return Ok(false);
        }
        self.wait_for_file_count(2)?;
        self.power_done = true;
        if self.mode == INTERRUPT {
            self.console_input_batched(COPY.as_bytes().to_vec(), 8)?;
            self.wait(|frame| Ok(active_copy(frame)?.is_some()))?;
            return Ok(true);
        }
        let id = format!("{:032x}", u128::from_be_bytes(boot_id(serial)?));
        self.console_input_batched(commands(&id).into_bytes(), 8)?;
        Ok(false)
    }
}

pub(super) fn validate(output: &str, boot: [u8; 16], mode: &str) -> Result<()> {
    cases::live_device(output, false)?;
    if boot != boot_id(output)? || boot == [0; 16] || output.contains(":FAIL ") {
        return Err(bad("AT21 guest startup identity or failure"));
    }
    let id = format!("{:032x}", u128::from_be_bytes(boot));
    let expected_len = if mode == INTERRUPT {
        COPY.len()
    } else {
        commands(&id).len()
    };
    let receipts = output
        .lines()
        .filter_map(|s| s.strip_prefix("RR:CONSOLE:INPUT seq="));
    if receipts
        .map(str::parse::<usize>)
        .ne((1..=expected_len).map(Ok))
    {
        return Err(bad("AT21 incomplete console input"));
    }
    let replies = json_lines(output, "RR:CONSOLE:REPLY ")?;
    if mode == INTERRUPT {
        if !replies.is_empty()
            || output.contains("RR:T12:")
            || active_copy(last_frame(output).ok_or_else(|| bad("AT21 missing cut frame"))?)?
                .is_none()
        {
            return Err(bad("AT21 cutoff outside outstanding copy"));
        }
        return Ok(());
    }
    let [_, write, shutdown] = replies.as_slice() else {
        return Err(bad("AT21 expected read, overwrite and shutdown replies"));
    };
    let mut last = 0;
    for (i, reply) in replies.iter().enumerate() {
        let seq = reply["operation_id"]
            .as_str()
            .and_then(|s| s.split_once(':'))
            .filter(|(prefix, _)| *prefix == id)
            .and_then(|(_, n)| n.parse::<u64>().ok())
            .ok_or_else(|| bad(format!("AT21 invalid operation identity: {reply}")))?;
        if reply["command_id"] != i + 1 || reply["ok"] != true || seq <= last {
            return Err(bad(format!("AT21 unexpected command reply: {reply}")));
        }
        last = seq;
    }
    let reference = &write["output"]["reference"];
    if write["output"]["kind"] != "overwritten"
        || reference["boot_id"] != id
        || reference["path"] != "/data/cycle.txt"
        || reference["generation"] != 1
        || shutdown["output"]["action"] != "Shutdown"
    {
        return Err(bad("AT21 overwrite reference or shutdown action"));
    }
    power::validate_request(output, shutdown, "Shutdown")
}

fn check_previous(output: &str, expected: &str) -> Result<()> {
    let replies = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let read = &replies
        .first()
        .ok_or_else(|| bad("AT21 missing marker read"))?["output"];
    let hex: String = expected.bytes().map(|b| format!("{b:02x}")).collect();
    if read["kind"] != "bytes"
        || read["text"] != expected
        || read["hex"] != hex
        || read["offset"] != 0
        || read["length"] != expected.len()
        || read["eof"] != true
    {
        return Err(bad(format!("AT21 previous marker differs: {read}")));
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(crate) enum Source<'a> {
    Development(&'a Path),
    Installed(&'a Path),
}

impl<'a> Source<'a> {
    fn disk(self) -> &'a Path {
        match self {
            Self::Development(path) | Self::Installed(path) => path,
        }
    }

    // 安装后只接入工作副本。原安装盘永远不进入 QEMU 参数。
    fn boot(self, working: &'a Path) -> BootSpec<'a> {
        let (boot_disk, data_disk) = match self {
            Self::Development(boot) => (boot, Some(working)),
            Self::Installed(_) => (working, None),
        };
        BootSpec {
            boot_disk,
            data_disk,
            readonly: false,
            mode: "",
        }
    }
}

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    input: Source<'_>,
) -> Result<()> {
    let source = input.disk();
    let data = vm_storage::clone_sparse(source, r)?;
    vm_storage::compare_unchanged(source, &data)?;
    let check = |r: &mut Runner, mode, marker: &str| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: fixture(marker),
                directories: vec![],
            },
        )
    };
    let mut previous = "0".repeat(32);
    check(r, "prepare", &previous)?;
    vm_fat::outside_unchanged(source, &data, m)?;
    let mut seen = BTreeSet::new();
    let mut digest = vm_fat::sha(&data, r)?;
    for cycle in 1..=CYCLES {
        let output = vm::boot_workbench_scenario(r, m, machine, input.boot(&data), NORMAL)?;
        check_previous(&output, &previous)?;
        let boot = boot_id(&output)?;
        if !seen.insert(boot) {
            return Err(bad("AT21 repeated boot identity"));
        }
        let id = format!("{:032x}", u128::from_be_bytes(boot));
        let evidence = check(r, "verify", &id)?;
        vm_fat::outside_unchanged(source, &data, m)?;
        let next_digest = vm_fat::sha(&data, r)?;
        if digest == next_digest {
            return Err(bad("AT21 unchanged disk after marker overwrite"));
        }
        r.record(&format!(
            "at21_cycle={cycle} previous={previous} boot_id={id} sha256={next_digest} fat={} outside_DATA=unchanged",
            evidence.display()
        ))?;
        println!("AT21 {cycle}/{CYCLES} guest-shutdown, FAT verified");
        previous = id;
        digest = next_digest;
    }
    let isolated = vm_storage::clone_sparse(&data, r)?;
    if vm_fat::sha(&isolated, r)? != digest {
        return Err(bad("AT21 interruption clone differs from final disk"));
    }
    let output = vm::boot_workbench_scenario(r, m, machine, input.boot(&isolated), INTERRUPT)?;
    if !seen.insert(boot_id(&output)?) {
        return Err(bad("AT21 interruption reused boot identity"));
    }
    let bytes = active_copy(last_frame(&output).ok_or_else(|| bad("AT21 missing frame"))?)?
        .ok_or_else(|| bad("AT21 missing active copy"))?;
    let observed = vm_fat::tools_with_files(
        c,
        r,
        m,
        &isolated,
        FatCheck {
            mode: "observe-interruption",
            files: vec![],
            directories: vec![],
        },
    )?;
    vm_fat::outside_unchanged(source, &isolated, m)?;
    if vm_fat::sha(&data, r)? != digest {
        return Err(bad(
            "AT21 normal-cycle disk changed during isolated observation",
        ));
    }
    let after = vm_fat::sha(&isolated, r)?;
    let status = |name| -> Result<u8> {
        fs::read_to_string(observed.join(name))?
            .trim()
            .parse::<u8>()
            .ok()
            .filter(|code| *code < 126)
            .ok_or_else(|| bad("AT21 independent tool failed to run"))
    };
    let listing = status("paths-exit.txt")?;
    let copy = status("observe-copy-exit.txt")?;
    let fsck = status("fsck-exit.txt")?;
    r.record(&format!(
        "at21_interruption=SIGKILL copy_accepted={bytes} source_bytes={SOURCE_BYTES} sha256_before={digest} sha256_after={after} original_disk=unchanged outside_DATA=unchanged mdir_exit={listing} mcopy_exit={copy} fsck_exit={fsck} observation={}",
        observed.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_installed_scenarios_boot_only_their_own_writable_copy() {
        let original = Path::new("installation/target.raw");
        for copy in ["cycles/disk.raw", "interrupt/disk.raw"].map(Path::new) {
            let spec = Source::Installed(original).boot(copy);
            assert_eq!(spec.boot_disk, copy);
            assert!(spec.data_disk.is_none());
            assert!(!spec.readonly);
            assert_eq!(spec.mode, "");
        }
        let dev = Path::new("development/disk.raw");
        let data = Path::new("cycles/disk.raw");
        let spec = Source::Development(dev).boot(data);
        assert_eq!(spec.boot_disk, dev);
        assert_eq!(spec.data_disk, Some(data));
        assert!(!spec.readonly);
    }

    #[test]
    fn previous_marker_requires_both_byte_and_text_views() {
        let read = r#"RR:CONSOLE:REPLY {"output":{"kind":"bytes","hex":"6139","text":"a9","length":2,"offset":0,"eof":true}}"#;
        check_previous(read, "a9").unwrap();
        assert!(check_previous(read, "b9").is_err());
        assert!(check_previous(&read.replace("6139", "6138"), "a9").is_err());
    }

    #[test]
    fn interruption_requires_partial_progress_in_the_original_directory() {
        let frame = "RR:T10:FRAME copy_bytes=4096 copy_operation=3 list_generation=0";
        assert_eq!(active_copy(frame).unwrap(), Some(4096));
        for finished in [
            frame.replace("4096", "0"),
            frame.replace("4096", &SOURCE_BYTES.to_string()),
            frame.replace("operation=3", "operation=0"),
            frame.replace("generation=0", "generation=1"),
        ] {
            assert_eq!(active_copy(&finished).unwrap(), None);
        }
    }
}
