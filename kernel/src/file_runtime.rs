//! 默认路径使用真实 DATA 服务；不创建演示文件，不引入宿主替身。
use crate::{block_driver::Driver, boot::Facts, platform_identity, serial::Serial};
use core::fmt::Write;
use radishroot_kernel::{
    services::{FileService, Output, Request, fat::FatBackend, path::Path},
    storage::gpt,
};
pub type Service<'a> = FileService<FatBackend<'a, Driver>>;
pub(crate) const WRITE_FLUSH_FAILURE: &str = "t21-write-flush";
pub(crate) const CHANGE_GAP: &str = "t22-change-gap";
pub(crate) const GAP_RESUME_GENERATION: u64 = 33;
pub(crate) const BLOCK_TIMEOUT: &str = "t23-block-timeout";
pub(crate) const RESET_UNCONFIRMED: &str = "t23-reset-unconfirmed";

pub(crate) fn timeout_case(mode: &str) -> bool {
    matches!(mode, BLOCK_TIMEOUT | RESET_UNCONFIRMED)
}

pub fn run(
    serial: &mut Serial,
    mut disk: Driver,
    layout: Result<gpt::Layout, gpt::Error>,
    facts: &Facts,
) -> ! {
    let id = platform_identity::read().unwrap_or_else(|code| {
        crate::interrupts::fatal(format_args!("RR:T08:FAIL code={code} stage=identity\n"))
    });
    if layout.is_ok() {
        disk.enable_service_recovery();
    }
    #[cfg(feature = "boot-test")]
    if timeout_case(facts.mode) {
        disk.inject_flush_timeout(facts.mode == RESET_UNCONFIRMED);
    }
    let backend = FatBackend::from_gpt(&mut disk, layout);
    #[cfg(feature = "boot-test")]
    if facts.mode == "t12-platform-fail" {
        let _ = writeln!(
            serial,
            "RR:T12:INJECTION stage=Platform mechanism=capability-reject"
        );
    }
    #[cfg(feature = "boot-test")]
    let backend = {
        let mut backend = backend;
        if matches!(facts.mode, "t10-file-sync" | "t11-file-sync") {
            backend.inject(radishroot_kernel::services::Stage::FileSync);
            let _ = writeln!(
                serial,
                "RR:T10:INJECTION stage=FileSync mechanism=adapter-once"
            );
        }
        if facts.mode == "t15-copy-fail" {
            backend.inject(radishroot_kernel::services::Stage::Copy);
            let _ = writeln!(
                serial,
                "RR:T15:INJECTION stage=Copy after_first_chunk=1 mechanism=adapter-once"
            );
        }
        if facts.mode == WRITE_FLUSH_FAILURE {
            backend.inject(radishroot_kernel::services::Stage::DeviceFlush);
            let _ = writeln!(
                serial,
                "RR:T21:INJECTION stage=DeviceFlush mechanism=adapter-once"
            );
        }
        let sync_failure = match facts.mode {
            "t12-volume-fail" => Some(radishroot_kernel::services::Stage::VolumeSync),
            "t12-flush-fail" => Some(radishroot_kernel::services::Stage::DeviceFlush),
            _ => None,
        };
        if let Some(stage) = sync_failure {
            backend.inject_sync(stage);
            let _ = writeln!(
                serial,
                "RR:T12:INJECTION stage={stage:?} mechanism=sync-adapter-once"
            );
        }
        backend
    };
    let mut files = FileService::new(backend, id).unwrap_or_else(|code| {
        crate::interrupts::fatal(format_args!(
            "RR:T08:FAIL code={code:?} stage=service-init\n"
        ))
    });
    if cfg!(feature = "boot-test") && facts.mode == CHANGE_GAP {
        let _ = writeln!(
            serial,
            "RR:T22:INJECTION pause_subscriber_until={GAP_RESUME_GENERATION}"
        );
    }
    let reply = files
        .execute(
            &Path::root(),
            Request::List {
                path: "/data",
                cursor: None,
            },
        )
        .expect("initial operation identity");
    let page = match reply.result {
        Ok(Output::List(page)) => Some(page),
        Err(e) => {
            let _ = writeln!(
                serial,
                "RR:T08:DEFAULT_ERROR code={:?} stage={:?} cause={:?}",
                e.code, e.stage, e.cause
            );
            None
        }
        _ => unreachable!(),
    };
    let _ = writeln!(
        serial,
        "RR:T08:DEFAULT entries={} more={} readonly={} generation={} operation={} boot_id={:032x}",
        page.as_ref().map_or(0, |p| p.entries.len()),
        u8::from(page.as_ref().is_some_and(|p| p.next.is_some())),
        files
            .volume()
            .map_or("unknown", |v| if v.read_only { "1" } else { "0" }),
        files.generation(),
        reply.operation_id.sequence,
        u128::from_be_bytes(id.0)
    );
    crate::runtime::run(serial, "", None, Some(facts), Some(&mut files));
}
