//! AT17 单挂载复制删除循环及隔离的压力对照。
mod verify;
use super::{Session, bad, copy_progress, fields, history, number};
use crate::{
    boot_image::{self, Manifest},
    build,
    config::Context,
    error::Result,
    process::Runner,
    vm::{self, Machine},
    vm_fat::{self, FatCheck},
    vm_graphics::read_serial,
    vm_runtime, vm_storage,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
pub(super) use verify::validate;

pub(super) const MODE: &str = "at17-resource-cycles";
const ROUNDS: usize = 100;
const LENGTH: usize = 513;
const COPY: &[u8] = b"cp source.bin clone.bin\r";
const READ_REMOVE: &[u8] = b"cat clone.bin\rrm clone.bin\r";
const OPERATIONS: &[u8] = b"operations\r";

pub(crate) fn execute(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    machine: &Machine,
    kernel: &Path,
    source: &Path,
) -> Result<()> {
    let data = vm_storage::clone_sparse(source, r)?;
    let check_files = |r: &mut Runner, mode| {
        vm_fat::tools_with_files(
            c,
            r,
            m,
            &data,
            FatCheck {
                mode,
                files: copy_progress::fixture(LENGTH, false),
                directories: vec![],
            },
        )
    };
    check_files(r, "prepare")?;
    let before = vm_fat::sha(&data, r)?;
    vm::boot_workbench(r, m, machine, source, &data, false, MODE)?;
    let after = vm_fat::sha(&data, r)?;
    check_files(r, "verify")?;
    vm_fat::outside_unchanged(source, &data, m)?;
    r.record(&format!("at17_cycles=pass rounds={ROUNDS} source_bytes={LENGTH} data_before={before} data_after={after} independent_fat=exact outside_DATA=unchanged"))?;

    let faults = build::kernel(c, r, true, true, true)?;
    vm_runtime::execute(
        c,
        r,
        m,
        machine,
        &faults,
        source,
        &["t06-alloc-failure", "t06-overflow"],
    )?;
    let wide = boot_image::create_display(&c.root, r, m, kernel, "", "1440x900x32")?;
    history::execute(c, r, m, machine, &wide)?;
    r.record("at17=pass cycles=100 heap_exhaustion=controlled_halt event_overflow=observed directory_and_long_output=verified")
}

impl Session {
    pub(super) fn data_io_counts(&mut self) -> Result<[u64; 3]> {
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| bad("AT17 missing QMP observer"))?;
        data_counts(&client.execute("query-blockstats", json!({}))?)
    }

    pub(super) fn resource_cycles_poll(&mut self) -> Result<bool> {
        if self.power_done {
            return Ok(false);
        }
        self.wait_for_file_count(1)?;
        let mut script = Vec::new();
        let initial_io = self.data_io_counts()?;
        for round in 1..=ROUNDS {
            for (command, generation, count) in
                [(COPY, round * 2 - 1, 2), (READ_REMOVE, round * 2, 1)]
            {
                self.console_input_batched_after(command.to_vec(), 8, script.len())?;
                script.extend_from_slice(command);
                let result = self.wait(|line| {
                    let f = fields(line)?;
                    Ok(number(&f, "list_generation")? == generation as u64
                        && number(&f, "entries")? == count
                        && number(&f, "list_ok")? == 1
                        && number(&f, "pending")? == 0
                        && number(&f, "copy_operation")? == 0)
                });
                if let Err(error) = result {
                    let log = read_serial(&self.serial)?;
                    let reply = log
                        .lines()
                        .rfind(|l| l.starts_with("RR:CONSOLE:REPLY "))
                        .unwrap_or("no reply");
                    return Err(bad(format!(
                        "AT17 round {round} generation {generation}: {error}; last reply: {reply}"
                    )));
                }
            }
        }
        let generation = number(&fields(&self.state()?)?, "generation")?;
        let after_cycles = self.data_io_counts()?;
        let previous_idle = quiet_ticks(&read_serial(&self.serial)?, generation)?.len();
        let deadline = (Instant::now() + Duration::from_secs(3)).min(self.deadline);
        loop {
            let log = read_serial(&self.serial)?;
            if quiet_ticks(&log, generation)?.len() >= previous_idle + 2 {
                break;
            }
            if Instant::now() >= deadline {
                return Err(bad("AT17 no two idle observations after last delete"));
            }
            thread::sleep(Duration::from_millis(20));
        }
        let after_idle = self.data_io_counts()?;
        if !initial_io
            .iter()
            .zip(after_cycles)
            .all(|(before, after)| after > *before)
            || after_cycles != after_idle
        {
            return Err(bad(format!(
                "AT17 DATA read/write/flush counts: initial={initial_io:?} after_cycles={after_cycles:?} after_idle={after_idle:?}"
            )));
        }
        let io = json!({
            "device": "os", "columns": ["rd_operations", "wr_operations", "flush_operations"],
            "initial": initial_io, "after_cycles": after_cycles, "after_idle": after_idle,
        });
        fs::write(
            self.directory.join("at17-block-io.json"),
            serde_json::to_vec_pretty(&io).map_err(|e| bad(e.to_string()))?,
        )?;
        self.console_input_batched_after(OPERATIONS.to_vec(), 8, script.len())?;
        script.extend_from_slice(OPERATIONS);
        fs::write(self.directory.join("at17-commands.bin"), script)?;
        self.power_done = true;
        self.command("shutdown", 1)?;
        Ok(false)
    }
}

fn quiet_ticks(log: &str, generation: u64) -> Result<Vec<u64>> {
    let mut ticks = vec![];
    for line in log.lines().filter(|l| l.starts_with("RR:T07:IDLE ")) {
        let f = fields(line)?;
        if number(&f, "generation")? == generation {
            if number(&f, "raw_dropped")? != 0 || number(&f, "pending")? != 0 {
                return Err(bad("AT17 activity or lost input during final idle window"));
            }
            ticks.push(number(&f, "ticks")?);
        }
    }
    Ok(ticks)
}

fn data_counts(reply: &Value) -> Result<[u64; 3]> {
    // QEMU 将唯一的可写 VirtIO DATA 盘配置为 id=os。引导盘和固件的 IO 单列。
    let disks = reply
        .as_array()
        .ok_or_else(|| bad("AT17 malformed QMP block stats"))?;
    let mut data = disks.iter().filter(|disk| disk["device"] == "os");
    let stats = &data
        .next()
        .filter(|_| data.next().is_none())
        .ok_or_else(|| bad("AT17 expected one QMP DATA device"))?["stats"];
    let count = |field: &str| {
        stats[field]
            .as_u64()
            .ok_or_else(|| bad(format!("AT17 missing DATA {field}")))
    };
    Ok([
        count("rd_operations")?,
        count("wr_operations")?,
        count("flush_operations")?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_observer_requires_one_writable_data_drive_and_all_three_counters() {
        let data = json!({"device":"os","stats":{"rd_operations":10,"wr_operations":4,"flush_operations":2}});
        let boot = json!({"device":"boot","stats":{"rd_operations":90}});
        assert_eq!(data_counts(&json!([boot, data])).unwrap(), [10, 4, 2]);
        assert!(data_counts(&json!([boot])).is_err());
        assert!(data_counts(&json!([data, data])).is_err());
        assert!(
            data_counts(&json!([{"device":"os","stats":{"rd_operations":10,"wr_operations":4}}]))
                .is_err()
        );
    }
}
