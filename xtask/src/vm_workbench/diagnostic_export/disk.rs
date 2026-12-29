//! A2 独立证据。目标盘只在启动前预置、来宾退出后只读检查。
use super::ExportFacts;
use crate::{
    boot_image::Manifest,
    config::Context,
    error::{Error, Result},
    process::Runner,
    vm_fat::{self, Expected, FatCheck},
};
use serde_json::{Deserializer, Value, json};
use std::{fs, path::Path};

pub(super) const KEEP: &[u8] = b"A2-cancel-must-preserve-this";
pub(super) const REPLACE: &[u8] = b"A2-stale-before-overwrite";
const MAX_BYTES: u64 = 64 * 1024;

fn bad(detail: &str) -> Error {
    Error::new("a2-diagnostic", detail)
}

pub(super) fn prepare(c: &Context, r: &mut Runner, m: &Manifest, disk: &Path) -> Result<()> {
    for mode in ["prepare", "verify"] {
        let files = [("keep", KEEP), ("replace", REPLACE)]
            .into_iter()
            .map(|(id, data)| Expected {
                id,
                path: format!("{id}.json"),
                bytes: data.to_vec(),
            })
            .collect();
        vm_fat::tools_with_files(
            c,
            r,
            m,
            disk,
            FatCheck {
                mode,
                files,
                directories: vec![],
            },
        )?;
    }
    Ok(())
}

pub(super) fn verify(
    c: &Context,
    r: &mut Runner,
    m: &Manifest,
    disk: &Path,
    facts: &ExportFacts,
) -> Result<()> {
    let output = vm_fat::tools_with_files(
        c,
        r,
        m,
        disk,
        FatCheck {
            mode: "workbench-diagnostic",
            files: vec![],
            directories: vec![],
        },
    )?;
    let paths = fs::read_to_string(output.join("paths.txt"))?;
    let status = fs::read_to_string(output.join("fsck-exit.txt"))?;
    check_listing(&paths, &status, &read_bounded(&output.join("keep.bin"))?)?;
    let created = read_bounded(&output.join("diagnostic-created.json"))?;
    let replaced = read_bounded(&output.join("diagnostic-replaced.json"))?;
    check_pair(facts, &created, &replaced, "kernel")?;
    for name in [
        "keep.bin",
        "diagnostic-created.json",
        "diagnostic-replaced.json",
    ] {
        crate::digest(&output.join(name), r)?;
    }
    r.record(&format!(
        "a2_independent_fat=pass output={} paths=3 keep_bytes=exact fsck_exit=0 independent_json=pass created={} created_bytes={} replaced={} replaced_bytes={}",
        output.display(), facts.created.0, created.len(), facts.replaced.0, replaced.len()
    ))
}

fn read_bounded(file: &Path) -> Result<Vec<u8>> {
    if fs::metadata(file)?.len() > MAX_BYTES {
        return Err(bad("readback exceeds diagnostic byte limit"));
    }
    Ok(fs::read(file)?)
}

fn check_listing(paths: &str, status: &str, keep: &[u8]) -> Result<()> {
    let mut names: Vec<_> = paths.lines().collect();
    names.sort_unstable();
    if names != ["::/keep.json", "::/new report.json", "::/replace.json"] {
        return Err(bad("unexpected FAT paths"));
    }
    if status.trim() != "0" || keep != KEEP {
        return Err(bad("unclean FAT or changed cancelled target"));
    }
    Ok(())
}

pub(super) fn reports(facts: &ExportFacts, created: &[u8], replaced: &[u8]) -> Result<()> {
    check_pair(facts, created, replaced, "host")
}

fn check_pair(facts: &ExportFacts, created: &[u8], replaced: &[u8], runtime: &str) -> Result<()> {
    if facts.boot.len() != 32
        || !facts.boot.bytes().all(|b| b.is_ascii_hexdigit())
        || facts.boot.bytes().all(|b| b == b'0')
    {
        return Err(bad("invalid boot identity"));
    }
    let first = snapshot(&facts.boot, &facts.created, created, runtime, 0)?;
    let second = snapshot(&facts.boot, &facts.replaced, replaced, runtime, 1)?;
    if first["disks"] != second["disks"] || first["volumes"] != second["volumes"] {
        return Err(bad("disk or volume changed across reports"));
    }
    if first["volumes"][0]["id"] != facts.volume
        || !facts.history.starts_with(records(&second, "operations")?)
    {
        return Err(bad("report differs from command volume or operations"));
    }
    for key in ["operations", "events"] {
        let prefix = records(&first, key)?;
        if !records(&second, key)?.starts_with(prefix) {
            return Err(bad("prior snapshot history changed"));
        }
    }
    let new = &records(&second, "operations")?[records(&first, "operations")?.len()..];
    let mut writes = new.iter().filter(|row| row["request_kind"] == "CreateText");
    let success = writes
        .next()
        .ok_or_else(|| bad("missing original creation"))?;
    if success["operation_id"] != facts.created.0
        || success["target"] != "/data/new report.json"
        || success["stage"] != "Complete"
        || success["status"] != "Succeeded"
        || success["partial_effect"]["written_bytes"] != facts.created.1
        || success["partial_effect"]["created"] != true
        || success["partial_effect"]["persistence_confirmed"] != true
        || !success.get("error").is_some_and(Value::is_null)
    {
        return Err(bad(
            "first creation missing or inconsistent in overwrite snapshot",
        ));
    }
    for target in ["/data/keep.json", "/data/replace.json"] {
        let row = writes
            .next()
            .ok_or_else(|| bad("missing conflict before overwrite"))?;
        if row["target"] != target
            || row["status"] != "Failed"
            || row["error"]["code"] != "AlreadyExists"
            || row["error"]["stage"] != "Create"
            || row["partial_effect"]["written_bytes"] != 0
            || row["partial_effect"]["may_have_changed"] != false
        {
            return Err(bad("conflict record or side effects changed"));
        }
    }
    if writes.next().is_some() || new.iter().any(|row| row["request_kind"] == "OverwriteText") {
        return Err(bad("unexpected write before explicit overwrite"));
    }
    Ok(())
}

fn records<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    let group = &value[key];
    if group["complete"] != true || group["evicted"] != 0 {
        return Err(bad("unexpected loss of history"));
    }
    group["records"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| bad("missing records"))
}

fn snapshot(
    boot: &str,
    expected: &(String, u64),
    bytes: &[u8],
    runtime: &str,
    generation: u64,
) -> Result<Value> {
    if bytes.len() as u64 != expected.1 || expected.1 > MAX_BYTES {
        return Err(bad("diagnostic length does not match operation"));
    }
    let root = ordered_report(bytes)?;
    let session = &root["session"];
    if root["schema"] != json!({"name":"radishroot.diagnostic","version":1})
        || session["boot_id"] != boot
        || session["version"] != env!("CARGO_PKG_VERSION")
        || session["runtime"] != runtime
        || session["export_operation_id"] != expected.0
        || !session
            .get("focus_operation_id")
            .is_some_and(Value::is_null)
        || root["scope"]
            != json!({"generation":generation,"contents_included":false,"sampled_before_export":true})
    {
        return Err(bad("diagnostic schema, session or sampling scope"));
    }
    let canonical = root.to_string();
    for marker in [KEEP, REPLACE] {
        if canonical
            .as_bytes()
            .windows(marker.len())
            .any(|part| part == marker)
        {
            return Err(bad("fixture contents leaked into diagnostic report"));
        }
    }
    let disks = root["disks"]
        .as_array()
        .ok_or_else(|| bad("missing disks"))?;
    let volumes = root["volumes"]
        .as_array()
        .ok_or_else(|| bad("missing volumes"))?;
    if runtime == "kernel" {
        if disks.len() != 1
            || volumes.len() != 1
            || disks[0]["read_only"] != false
            || volumes[0]["read_only"] != false
            || disks[0]["flush_support"] != true
            || volumes[0]["flush_support"] != true
            || volumes[0]["mount_state"] != "ready"
            || !volumes[0]
                .get("failure_operation_id")
                .is_some_and(Value::is_null)
        {
            return Err(bad("expected healthy writable guest storage"));
        }
        let Some([frames, heap]) = root["memory"]["scopes"].as_array().map(Vec::as_slice) else {
            return Err(bad("missing guest memory scopes"));
        };
        for (scope, name) in [(frames, "usable-frames"), (heap, "heap")] {
            let [Some(total), Some(tracked), Some(allocated)] =
                ["total_bytes", "tracked_bytes", "allocated_bytes"].map(|key| scope[key].as_u64())
            else {
                return Err(bad("missing guest memory counters"));
            };
            if scope["name"] != name || total < tracked || tracked < allocated {
                return Err(bad("inconsistent guest memory scopes"));
            }
        }
    } else if !root["memory"].is_null() {
        return Err(bad("expected no kernel memory source in host scenario"));
    }
    // 本专项没有记录淘汰。采样须包含当前操作之前的所有操作，排除导出本身。
    let operations = records(&root, "operations")?;
    if operations.is_empty() || expected.0 != format!("{boot}:{}", operations.len() + 1) {
        return Err(bad("snapshot does not stop before its export"));
    }
    for (index, row) in operations.iter().enumerate() {
        if row["operation_id"] != format!("{boot}:{}", index + 1) {
            return Err(bad("out-of-order or foreign operation"));
        }
    }
    let events = records(&root, "events")?;
    // 本例的短请求顺序执行。每组最后的阶段事件必须和对应操作的终态一致。
    let mut next = 0;
    for op in operations {
        let start = next;
        while next < events.len() && events[next]["operation_id"] == op["operation_id"] {
            let event = &events[next];
            if event["sequence"] != next + 1
                || !event["stage"].is_string()
                || !event["status"].is_string()
            {
                return Err(bad("invalid diagnostic event"));
            }
            next += 1;
        }
        if next == start
            || events[next - 1]["stage"] != op["stage"]
            || events[next - 1]["status"] != op["status"]
        {
            return Err(bad("missing or inconsistent terminal event"));
        }
    }
    if next != events.len() {
        return Err(bad("unexpected events after last sampled operation"));
    }
    Ok(root)
}

// serde_json::Value 的对象不保留键顺序。按 ADR 0003 的顶层顺序逐项交给标准解析器。
fn ordered_report(bytes: &[u8]) -> Result<Value> {
    let text = std::str::from_utf8(bytes).map_err(|_| bad("report is not UTF-8"))?;
    const WS: [char; 4] = [' ', '\n', '\r', '\t'];
    let mut tail = text
        .trim_start_matches(WS)
        .strip_prefix('{')
        .ok_or_else(|| bad("expected JSON object"))?;
    let mut root = Value::Object(Default::default());
    for key in [
        "schema",
        "session",
        "memory",
        "disks",
        "volumes",
        "operations",
        "events",
        "scope",
    ] {
        if key != "schema" {
            tail = tail
                .trim_start_matches(WS)
                .strip_prefix(',')
                .ok_or_else(|| bad("missing field delimiter"))?;
        }
        tail = tail
            .trim_start_matches(WS)
            .strip_prefix(&format!("\"{key}\""))
            .and_then(|s| s.trim_start_matches(WS).strip_prefix(':'))
            .ok_or_else(|| bad("missing or misordered report field"))?;
        let mut stream = Deserializer::from_str(tail).into_iter::<Value>();
        root[key] = stream
            .next()
            .ok_or_else(|| bad("missing report field"))?
            .map_err(|_| bad("malformed JSON field"))?;
        tail = &tail[stream.byte_offset()..];
    }
    if tail.trim_matches(WS) != "}" {
        return Err(bad("unexpected data after diagnostic fields"));
    }
    Ok(root)
}

#[cfg(test)]
mod tests;
