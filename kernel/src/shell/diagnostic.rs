//! 候选 A 的诊断快照。只投影共享服务已有的状态与操作元数据。
use super::{render, status};
use crate::{
    runtime_contract::MemoryStats,
    services::{Backend, FileService, OperationId},
};
use alloc::string::String;
use core::fmt::{self, Write};

struct BoundedJson {
    text: String,
    limit: usize,
}

impl BoundedJson {
    fn new(limit: usize) -> Result<Self, ()> {
        let mut text = String::new();
        text.try_reserve_exact(limit).map_err(|_| ())?;
        Ok(Self { text, limit })
    }

    fn finish(self) -> String {
        self.text
    }
}

impl Write for BoundedJson {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let length = self.text.len().checked_add(value.len()).ok_or(fmt::Error)?;
        if length > self.limit {
            return Err(fmt::Error);
        }
        self.text.push_str(value);
        Ok(())
    }
}

fn hex_id(w: &mut impl Write, id: [u8; 16]) -> fmt::Result {
    write!(w, "\"{:032x}\"", u128::from_be_bytes(id))
}

fn optional_operation(w: &mut impl Write, id: Option<OperationId>) -> fmt::Result {
    match id {
        Some(id) => render::id(w, id),
        None => w.write_str("null"),
    }
}

fn memory(w: &mut impl Write, source: Option<status::MemorySource>) -> fmt::Result {
    let Some(source) = source else {
        return w.write_str("null");
    };
    w.write_str("{")?;
    let stats = source();
    w.write_str("\"scopes\":[")?;
    for (index, stat) in stats.iter().enumerate() {
        if index != 0 {
            w.write_char(',')?;
        }
        write_memory_scope(w, *stat)?;
    }
    w.write_str("]}")
}

fn write_memory_scope(w: &mut impl Write, stats: MemoryStats) -> fmt::Result {
    write!(
        w,
        "{{\"name\":\"{}\",\"total_bytes\":{},\"tracked_bytes\":{},\"allocated_bytes\":{}}}",
        stats.scope.name(),
        stats.total_bytes,
        stats.tracked_bytes,
        stats.allocated_bytes
    )
}

fn disk(w: &mut impl Write, disk: Option<crate::services::DiskInfo>) -> fmt::Result {
    let Some(disk) = disk else {
        return w.write_str("[]");
    };
    w.write_str("[{\"id\":")?;
    hex_id(w, disk.id.0)?;
    w.write_str(",\"capacity_bytes\":")?;
    match disk.capacity_bytes {
        Some(capacity) => write!(w, "{capacity}")?,
        None => w.write_str("null")?,
    }
    write!(
        w,
        ",\"read_only\":{},\"flush_support\":{}}}]",
        disk.read_only, disk.flush_support
    )
}

fn volume(
    w: &mut impl Write,
    volume: Option<crate::services::VolumeInfo>,
    failure: Option<OperationId>,
) -> fmt::Result {
    let Some(volume) = volume else {
        return w.write_str("[]");
    };
    w.write_str("[{")?;
    w.write_str("\"id\":")?;
    hex_id(w, volume.id.0)?;
    write!(
        w,
        ",\"capacity_bytes\":{},\"read_only\":{},\"flush_support\":{},\"mount_state\":\"{}\",\"failure_operation_id\":",
        volume.capacity_bytes,
        volume.read_only,
        volume.flush_support,
        volume.mount_state.name()
    )?;
    optional_operation(w, failure)?;
    write!(w, ",\"gpt_primary_issue\":")?;
    match volume.gpt_primary_issue {
        Some(issue) => render::string(w, issue.name())?,
        None => w.write_str("null")?,
    }
    write!(w, ",\"gpt_backup_issue\":")?;
    match volume.gpt_backup_issue {
        Some(issue) => render::string(w, issue.name())?,
        None => w.write_str("null")?,
    }
    w.write_str("}]")
}

fn operations<B: Backend>(w: &mut impl Write, files: &FileService<B>) -> fmt::Result {
    write!(
        w,
        "{{\"complete\":{},\"evicted\":{},\"records\":[",
        files.operations.evicted == 0,
        files.operations.evicted
    )?;
    for (index, record) in files.operations.iter().enumerate() {
        if index != 0 {
            w.write_char(',')?;
        }
        render::record(w, record)?;
    }
    w.write_str("]}")
}

fn events<B: Backend>(w: &mut impl Write, files: &FileService<B>) -> fmt::Result {
    write!(
        w,
        "{{\"complete\":{},\"evicted\":{},\"records\":[",
        files.events.evicted == 0,
        files.events.evicted
    )?;
    for (index, event) in files.events.iter().enumerate() {
        if index != 0 {
            w.write_char(',')?;
        }
        w.write_str("{\"operation_id\":")?;
        render::id(w, event.operation_id)?;
        write!(
            w,
            ",\"sequence\":{},\"stage\":\"{:?}\",\"status\":\"{:?}\"}}",
            event.seq, event.stage, event.status
        )?;
    }
    w.write_str("]}")
}

pub(crate) fn snapshot<B: Backend>(
    files: &FileService<B>,
    memory_source: Option<status::MemorySource>,
    focus: Option<OperationId>,
    export_operation: OperationId,
) -> Result<String, ()> {
    let mut json = BoundedJson::new(crate::services::MAX_BYTES)?;
    let runtime = if cfg!(target_os = "none") {
        "kernel"
    } else {
        "host"
    };
    write!(
        json,
        "{{\"schema\":{{\"name\":\"radishroot.diagnostic\",\"version\":1}},\"session\":{{\"boot_id\":"
    )
    .map_err(|_| ())?;
    hex_id(&mut json, files.boot_id().0).map_err(|_| ())?;
    write!(
        json,
        ",\"version\":\"{}\",\"runtime\":\"{}\",\"export_operation_id\":",
        env!("CARGO_PKG_VERSION"),
        runtime
    )
    .map_err(|_| ())?;
    render::id(&mut json, export_operation).map_err(|_| ())?;
    write!(json, ",\"focus_operation_id\":").map_err(|_| ())?;
    optional_operation(&mut json, focus).map_err(|_| ())?;
    write!(json, "}},\"memory\":").map_err(|_| ())?;
    memory(&mut json, memory_source).map_err(|_| ())?;
    write!(json, ",\"disks\":").map_err(|_| ())?;
    disk(&mut json, files.disk()).map_err(|_| ())?;
    write!(json, ",\"volumes\":").map_err(|_| ())?;
    volume(&mut json, files.volume(), files.volume_failure()).map_err(|_| ())?;
    write!(json, ",\"operations\":").map_err(|_| ())?;
    operations(&mut json, files).map_err(|_| ())?;
    write!(json, ",\"events\":").map_err(|_| ())?;
    events(&mut json, files).map_err(|_| ())?;
    write!(
        json,
        ",\"scope\":{{\"generation\":{},\"contents_included\":false,\"sampled_before_export\":true}}}}",
        files.generation()
    )
    .map_err(|_| ())?;
    Ok(json.finish())
}
