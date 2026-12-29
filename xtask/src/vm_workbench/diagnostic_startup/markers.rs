//! 先核对设备和首错，再允许工作台的导出拒绝。关机拒绝不能触发平台动作。
use super::{Case, Result, bad, trace};
use crate::vm::{fields, number};

fn storage(case: Case, output: &str) -> Result<()> {
    let lines: Vec<_> = output
        .lines()
        .filter(|l| l.starts_with("RR:T04:"))
        .collect();
    match case {
        Case::NoVolume => {
            // 只读导出防止固件自动修复。只读保护 MBR 与主备表头，不读 DATA。
            if lines
                != [
                    "RR:T04:ENTER",
                    "RR:T04:DEVICE sectors=2097152 block_size=512 readonly=1 flush=1 queue=16",
                    "RR:T04:GPT_UNMOUNTABLE code=GPT_INVALID cause=Invalid { primary: HeaderCrc, backup: HeaderCrc }",
                    "RR:T04:STOP reset=confirmed bus_master=0 allocations=0 shared=0 requests=3 flushes=0",
                ]
            {
                return Err(bad("startup GPT diagnosis, access or device stop"));
            }
        }
        Case::MountFailure => {
            let [enter, device, gpt, protection, read, live, ready] = lines.as_slice() else {
                return Err(bad("startup FAT device sequence"));
            };
            if *enter != "RR:T04:ENTER"
                || *device
                    != "RR:T04:DEVICE sectors=2097152 block_size=512 readonly=0 flush=1 queue=16"
                || *gpt
                    != concat!(
                        "RR:T04:GPT data_start=264192 data_sectors=1832927 esp_start=2048 esp_sectors=262144 ",
                        "degraded=0 readonly=0 disk_guid=11111111-2222-4333-8444-555555555555 data_guid=12345678-1234-4234-8234-123456789abc"
                    )
                || *protection
                    != "RR:T04:PROTECTION bounds_rejected=6 readonly_rejected=0 submitted=0"
                || !read.starts_with("RR:T04:READ length=512 checksum=0x")
                || number(&fields(read)?, "checksum")? == 0
                || *live != "RR:T04:LIVE owner=file-service requests=6 flushes=0"
                || *ready != "RR:T04:READY mode=probe"
            {
                return Err(bad("startup FAT layout, writable device or ownership"));
            }
        }
        _ => return Err(bad("unexpected startup fault")),
    }
    Ok(())
}

pub(super) fn check(case: Case, output: &str, boot: &str) -> Result<()> {
    storage(case, output)?;
    let (readonly, state) = if case == Case::NoVolume {
        ("unknown", "Unavailable")
    } else {
        ("0", "Offline")
    };
    let markers = [
        "RR:T04:",
        "RR:T08:",
        "RR:T07:ENTER ",
        "RR:T07:INJECT ",
        "RR:T10:INJECTION ",
        "RR:T11:PAGE ",
        "RR:T11:ITEM ",
        "RR:T12:",
        "RR:CONSOLE:REPLY ",
        "RR:CONSOLE:INPUT",
    ];
    let error = format!(
        "RR:T08:DEFAULT_ERROR code=Corrupt stage=Mount cause={}",
        trace::cause(case)
    );
    let default = format!(
        "RR:T08:DEFAULT entries=0 more=0 readonly={readonly} generation=0 operation=1 boot_id={boot}"
    );
    let available = format!("RR:T08:AVAILABLE generation=0 state={state}");
    // 设备探测必须先完成，不能将别处拼接的同组记录当作启动证据。
    if !output
        .lines()
        .filter(|line| markers.iter().any(|p| line.starts_with(p)))
        .skip_while(|line| line.starts_with("RR:T04:"))
        .eq([
            error.as_str(),
            default.as_str(),
            available.as_str(),
            "RR:T07:ENTER case=normal",
            "RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=0",
        ])
    {
        return Err(bad("startup fault, refresh, console or platform action"));
    }
    Ok(())
}
