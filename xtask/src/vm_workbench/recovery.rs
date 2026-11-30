//! T22 在真实工作台消费遗漏的变更，核对操作保留边界和同盘重启身份。
use super::{Session, Snapshot, bad, cases, fields, json_lines, number};
use crate::{
    boot_image::{self, Manifest},
    build,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, BootSpec, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_graphics::read_serial,
    vm_storage,
};
use serde_json::Value;

pub(crate) const CHANGE_GAP: &str = "t22-change-gap";
const WRITES: usize = 33;
const READS: usize = 219;
const CAPACITY: usize = 256;

#[derive(Clone, Copy)]
pub(crate) enum Boot {
    Gap,
    Reopen { previous: [u8; 16] },
}

fn id(boot: [u8; 16], sequence: usize) -> String {
    format!("{:032x}:{sequence}", u128::from_be_bytes(boot))
}

fn boot_id(output: &str) -> Result<[u8; 16]> {
    let startup = output
        .lines()
        .find(|line| line.starts_with("RR:CONSOLE:READY "))
        .ok_or_else(|| bad("T22 missing console startup"))?;
    let facts = fields(startup)?;
    u128::from_str_radix(
        facts
            .get("boot_id")
            .ok_or_else(|| bad("T22 missing boot identity"))?,
        16,
    )
    .map(u128::to_be_bytes)
    .map_err(|_| bad("T22 invalid boot identity"))
}

fn fixture(after: bool) -> Vec<Expected> {
    let mut files = vec![Expected {
        id: "seed",
        path: "seed.txt".into(),
        bytes: if after {
            b"after".to_vec()
        } else {
            b"before".to_vec()
        },
    }];
    if after {
        files.extend((0..30).map(|at| Expected {
            id: "gap",
            path: format!("gap{at:02}.txt"),
            bytes: b"x".to_vec(),
        }));
    }
    files
}

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    source: &std::path::Path,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, r)?;
    let check = |r: &mut Runner, mode, after| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: fixture(after),
                directories: vec![],
            },
        )
    };
    check(r, "prepare", false)?;
    let kernel = build::kernel(c, r, true, true, true)?;
    let boot = boot_image::create(&c.root, r, m, &kernel, CHANGE_GAP)?;
    let first = vm::boot_recovery(
        r,
        m,
        machine,
        BootSpec {
            boot_disk: &boot,
            data_disk: Some(&data),
            readonly: false,
            mode: CHANGE_GAP,
        },
        Boot::Gap,
    )?;
    let previous = boot_id(&first)?;
    check(r, "verify", true)?;
    vm_fat::outside_unchanged(source, &data, m)?;
    let checksum = vm_fat::sha(&data, r)?;
    vm::boot_recovery(
        r,
        m,
        machine,
        BootSpec {
            boot_disk: source,
            data_disk: Some(&data),
            readonly: true,
            mode: "",
        },
        Boot::Reopen { previous },
    )?;
    if vm_fat::sha(&data, r)? != checksum {
        return Err(bad("T22 read-only reopen changed the DATA disk"));
    }
    r.record(&format!("t22=pass gap_generations=33 retained_records=256 first_eviction_at=257 natural_power_exits=2 independent_files=31 readonly_sha256={checksum}"))?;
    println!("T22 recovery: event gap, record eviction and same-disk boot isolation verified");
    Ok(())
}

fn console_commands(boot: [u8; 16]) -> Vec<u8> {
    let mut input = String::from("mv seed.txt moved.txt\rrm moved.txt\rwrite seed.txt after\r");
    for at in 0..30 {
        input.push_str(&format!("write gap{at:02}.txt x\r"));
    }
    for _ in 0..READS {
        input.push_str("cat seed.txt\r");
    }
    input.push_str("operations\rcat seed.txt\roperations\r");
    for sequence in [1, 2, 258] {
        input.push_str(&format!("inspect operation {}\r", id(boot, sequence)));
    }
    input.into_bytes()
}

impl Session {
    pub(super) fn recovery_poll(&mut self, boot: Boot) -> Result<bool> {
        if self.power_done {
            return Ok(false);
        }
        let current = boot_id(&read_serial(&self.serial)?)?;
        let count = match boot {
            Boot::Gap => {
                self.command("ls", 1)?;
                self.type_text("pwd")?;
                self.console_input_batched(console_commands(current), 8)?;
                self.wait(|line| {
                    let state = fields(line)?;
                    Ok(state.get("update") == Some(&"refreshed")
                        && number(&state, "list_generation")? == 33
                        && number(&state, "pending")? == 0)
                })?;
                self.snapshot("t22-gap-refreshed")?;
                self.click(965, 140)?;
                self.wait(|line| {
                    let state = fields(line)?;
                    Ok(state.get("focus") == Some(&"Locate") && number(&state, "pending")? == 0)
                })?;
                self.snapshot("t22-old-reference")?;
                self.click(590, 116)?;
                self.wait_for_focus("CloseDetails")?;
                self.snapshot("t22-original-details")?;
                self.tap("ret")?;
                self.wait_for_focus("Input")?;
                self.tap("ret")?;
                self.wait(|line| Ok(number(&fields(line)?, "results")? == 2))?;
                self.command(&format!("inspect operation {}", id(current, 1)), 3)?;
                self.snapshot("t22-record-evicted")?;
                self.command("operations", 4)?;
                self.snapshot("t22-operations")?;
                5
            }
            Boot::Reopen { previous } => {
                self.command("cat seed.txt", 1)?;
                self.command(&format!("inspect operation {}", id(previous, 3)), 2)?;
                self.snapshot("t22-foreign-boot")?;
                self.command(&format!("inspect operation {}", id(current, 3)), 3)?;
                self.snapshot("t22-current-boot")?;
                4
            }
        };
        self.power_done = true;
        self.command("shutdown", count)?;
        Ok(false)
    }
}

fn records(reply: &Value, boot: [u8; 16], evicted: usize) -> Result<()> {
    let output = &reply["output"];
    let rows = output["records"]
        .as_array()
        .ok_or_else(|| bad("T22 operations has no records"))?;
    if reply["ok"] != true
        || !reply["operation_id"].is_null()
        || output["evicted"] != evicted
        || rows.len() != CAPACITY
        || rows
            .iter()
            .enumerate()
            .any(|(at, record)| record["operation_id"] != id(boot, at + 1 + evicted))
    {
        return Err(bad(format!(
            "T22 retained operation range with {evicted} evicted"
        )));
    }
    Ok(())
}

fn validate_console(output: &str, boot: [u8; 16]) -> Result<()> {
    let console = json_lines(output, "RR:CONSOLE:REPLY ")?;
    let end = WRITES + READS;
    let [at_limit, overflow, after_limit, evicted, retained, unknown] =
        console.get(end..).unwrap_or_default()
    else {
        return Err(bad("T22 missing COM1 operation boundary replies"));
    };
    if console[..end].iter().any(|reply| reply["ok"] != true)
        || console[..WRITES]
            .iter()
            .enumerate()
            .any(|(at, reply)| reply["operation_id"] != id(boot, at + 4))
        || overflow["operation_id"] != id(boot, 257)
        || overflow["ok"] != true
        || evicted["error"]["kind"] != "OperationEvicted"
        || evicted["error"]["evicted"] != 1
        || retained["output"]["record"]["operation_id"] != id(boot, 2)
        || retained["output"]["events"] != serde_json::json!([])
        || retained["output"]["events_evicted"].as_u64().unwrap_or(0) == 0
        || unknown["error"]["kind"] != "OperationUnavailable"
    {
        return Err(bad("T22 COM1 eviction or stage event evidence"));
    }
    records(at_limit, boot, 0)?;
    records(after_limit, boot, 1)?;
    let sequences = output
        .lines()
        .filter_map(|line| line.strip_prefix("RR:CONSOLE:INPUT seq="));
    if !sequences
        .map(str::parse::<usize>)
        .eq((1..=console_commands(boot).len()).map(Ok))
    {
        return Err(bad("T22 COM1 byte receipts"));
    }
    Ok(())
}

pub(super) fn validate(
    output: &str,
    boot: [u8; 16],
    snapshots: &[Snapshot],
    scenario: Boot,
) -> Result<()> {
    cases::live_device(output, matches!(scenario, Boot::Reopen { .. }))?;
    if boot_id(output)? != boot {
        return Err(bad("T22 inconsistent boot identity"));
    }
    let gui = json_lines(output, "RR:T10:REPLY ")?;
    match scenario {
        Boot::Gap => {
            validate_console(output, boot)?;
            let [old, draft, evicted, operations, _shutdown] = gui.as_slice() else {
                return Err(bad("T22 workbench command count"));
            };
            if old["operation_id"] != id(boot, 3)
                || old["output"]["entries"][0]["name"] != "seed.txt"
                || old["output"]["entries"][0]["reference"]["generation"] != 0
                || draft["output"]["kind"] != "directory"
                || evicted["error"]["kind"] != "OperationEvicted"
                || evicted["error"]["evicted"] != 2
            {
                return Err(bad("T22 old result, draft or workbench eviction"));
            }
            records(operations, boot, 2)?;
            let [_, gap, stale, details, _, _] = snapshots else {
                return Err(bad("T22 frame count"));
            };
            for frame in [gap, stale] {
                let facts = fields(&frame.frame)?;
                if number(&facts, "entries")? != 31
                    || number(&facts, "input_bytes")? != 3
                    || number(&facts, "list_generation")? != 33
                    || number(&facts, "change")? != 0
                    || number(&facts, "results")? != 1
                {
                    return Err(bad("T22 refreshed page, stale selection or draft"));
                }
            }
            let detail = json_lines(output, "RR:T10:DETAIL ")?;
            if fields(&stale.frame)?.get("focus") != Some(&"Locate")
                || fields(&details.frame)?.get("focus") != Some(&"CloseDetails")
                || detail.len() != 1
                || detail[0]["output"]["record"]["operation_id"] != id(boot, 3)
                || !output.contains("RR:T22:INJECTION pause_subscriber_until=33")
                || !output
                    .contains("RR:T11:PAGE query=37 generation=33 source=0 update=refreshed ok=1")
            {
                return Err(bad("T22 workbench did not recover from the real gap"));
            }
            super::demo::ink(
                stale,
                12,
                740,
                "Stale reference. List again and reselect.",
                [134, 89, 27],
                0xe2d08ef9632fe28e,
            )?;
            let mut actual = Vec::new();
            for line in output
                .lines()
                .filter(|line| line.starts_with("RR:T11:ITEM query=37 "))
            {
                let facts = fields(line)?;
                actual.push(
                    *facts
                        .get("name")
                        .ok_or_else(|| bad("T22 missing re-queried item name"))?,
                );
            }
            actual.sort_unstable();
            let mut expected: Vec<String> = fixture(true)
                .iter()
                .map(|file| {
                    file.path
                        .bytes()
                        .map(|byte| format!("{byte:02x}"))
                        .collect()
                })
                .collect();
            expected.sort_unstable();
            if actual != expected {
                return Err(bad("T22 re-queried directory entries"));
            }
        }
        Boot::Reopen { previous } => {
            let [cat, foreign, current, _shutdown] = gui.as_slice() else {
                return Err(bad("T22 reopen command count"));
            };
            if previous == boot
                || cat["operation_id"] != id(boot, 3)
                || cat["output"]["hex"] != "6166746572"
                || foreign["error"]["kind"] != "ForeignBoot"
                || !foreign["operation_id"].is_null()
                || current["output"]["record"]["operation_id"] != id(boot, 3)
                || snapshots.len() != 3
            {
                return Err(bad("T22 same-sequence operation boot isolation"));
            }
        }
    }
    Ok(())
}
