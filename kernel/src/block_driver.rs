//! 固定 modern VirtIO-blk 后端：库提供 PCI / queue，项目拥有有界协议与资源终态。
use crate::{
    pci,
    platform_memory::{self, VirtioHal},
    serial::Serial,
};
use core::{fmt::Write, mem::ManuallyDrop};
use radishroot_kernel::runtime_contract::{
    REQUEST_NS, REQUEST_POLLS, RESET_NS, RESET_POLLS, Wait, WaitError,
};
use radishroot_kernel::storage::block::{self, BlockDevice, Error, Info, Kind, Stage};
use virtio_drivers::{
    queue::VirtQueue,
    transport::{
        DeviceStatus, Transport,
        pci::{PciTransport, bus::DeviceFunction},
    },
};

const VERSION_1: u64 = 1 << 32;
const RO: u64 = 1 << 5;
const FLUSH: u64 = 1 << 9;
const QUEUE_SIZE: usize = 16;

pub struct Driver {
    transport: ManuallyDrop<PciTransport>,
    queue: ManuallyDrop<VirtQueue<VirtioHal, QUEUE_SIZE>>,
    bdf: DeviceFunction,
    info: Info,
    stopped: bool,
    service_recovery: bool,
    timeout_next: bool,
    deadline_test: bool,
    #[cfg(feature = "boot-test")]
    flush_timeout: Option<bool>,
    unsupported_next: bool,
    pub requests: u64,
    pub flushes: u64,
}
fn protocol(stage: Stage) -> Error {
    Error::new(Kind::Protocol, stage, 0)
}
impl Driver {
    pub fn new(device: pci::Device, reject_flush: bool) -> Result<Self, Error> {
        let mut transport = device.transport;
        let features = transport.read_device_features();
        if features & VERSION_1 == 0 {
            return Err(Error::new(Kind::Configuration, Stage::Initialize, 0));
        }
        if features & FLUSH == 0 || reject_flush {
            return Err(Error::new(Kind::FlushUnsupported, Stage::Initialize, 0));
        }
        // 不调用 begin_init / read_consistent：这些库 helper 的等待或重试没有预算。
        transport.set_status(DeviceStatus::ACKNOWLEDGE | DeviceStatus::DRIVER);
        transport.write_driver_features(features & (VERSION_1 | RO | FLUSH));
        let negotiated =
            DeviceStatus::ACKNOWLEDGE | DeviceStatus::DRIVER | DeviceStatus::FEATURES_OK;
        transport.set_status(negotiated);
        if transport.get_status() != negotiated {
            return Err(protocol(Stage::Initialize));
        }
        let mut sectors = None;
        for _ in 0..64 {
            let before = transport.read_config_generation();
            let low: u32 = transport
                .read_config_space(0)
                .map_err(|_| protocol(Stage::Initialize))?;
            let high: u32 = transport
                .read_config_space(4)
                .map_err(|_| protocol(Stage::Initialize))?;
            if transport.read_config_generation() == before {
                sectors = Some(u64::from(low) | (u64::from(high) << 32));
                break;
            }
        }
        let sectors = sectors.ok_or(protocol(Stage::Initialize))?;
        if !(68..=u64::MAX / 512).contains(&sectors) {
            return Err(Error::new(Kind::Range, Stage::Initialize, 0));
        }
        let mut queue = ManuallyDrop::new(
            VirtQueue::new(&mut *transport, 0, false, false)
                .map_err(|_| protocol(Stage::Initialize))?,
        );
        queue.set_dev_notify(false);
        platform_memory::device_enabled().map_err(|_| protocol(Stage::Initialize))?;
        pci::bus_master(device.bdf, true).map_err(|_| protocol(Stage::Initialize))?;
        transport.set_status(negotiated | DeviceStatus::DRIVER_OK);
        if transport.get_status() != negotiated | DeviceStatus::DRIVER_OK {
            return Err(protocol(Stage::Initialize));
        }
        Ok(Self {
            transport,
            queue,
            bdf: device.bdf,
            info: Info {
                sectors,
                readonly: features & RO != 0,
                flush: true,
            },
            stopped: false,
            service_recovery: false,
            timeout_next: false,
            deadline_test: false,
            #[cfg(feature = "boot-test")]
            flush_timeout: None,
            unsupported_next: false,
            requests: 0,
            flushes: 0,
        })
    }
    pub fn inject_timeout(&mut self) {
        self.timeout_next = true;
    }
    pub fn enable_service_recovery(&mut self) {
        self.service_recovery = true;
    }
    pub fn inject_deadline_timeout(&mut self) {
        if !cfg!(feature = "boot-test") {
            panic!("fault injection requires boot-test");
        }
        self.timeout_next = true;
        self.deadline_test = true;
    }
    pub fn inject_unsupported(&mut self) {
        self.unsupported_next = true;
    }
    #[cfg(feature = "boot-test")]
    pub fn inject_flush_timeout(&mut self, hide_reset_confirmation: bool) {
        self.flush_timeout = Some(hide_reset_confirmation);
    }
    fn header(&mut self, operation: u32, lba: u64) -> [u8; 16] {
        let mut header = [0u8; 16];
        let kind = if self.unsupported_next {
            self.unsupported_next = false;
            u32::MAX
        } else {
            operation
        };
        header[..4].copy_from_slice(&kind.to_le_bytes());
        header[8..].copy_from_slice(&lba.to_le_bytes());
        header
    }
    fn request<'a>(
        &mut self,
        inputs: &'a [&'a [u8]],
        outputs: &'a mut [&'a mut [u8]],
        stage: Stage,
        lba: u64,
    ) -> Result<u32, Error> {
        if self.stopped {
            return Err(Error::new(Kind::Offline, stage, lba));
        }
        #[cfg(feature = "boot-test")]
        let injected_reset = if stage == Stage::Flush {
            self.flush_timeout.take()
        } else {
            None
        };
        #[cfg(not(feature = "boot-test"))]
        let injected_reset: Option<bool> = None;
        let start = crate::clock::now().map_err(|_| Error::new(Kind::Clock, stage, lba))?;
        let mut wait = Wait::new(
            start,
            REQUEST_NS,
            if self.deadline_test || injected_reset.is_some() {
                u64::MAX
            } else {
                REQUEST_POLLS
            },
        )
        .map_err(|_| Error::new(Kind::Clock, stage, lba))?;
        platform_memory::begin_request().map_err(|_| protocol(stage))?;
        // SAFETY: header / data / status 保持在本次调用栈，唯一请求；所有地址由 HAL bounce 管理。
        // 匹配 used token 后才 pop / copy-back；未完成时在缓冲仍存活的本帧内确认设备停止，或隔离停机。
        let added = unsafe { self.queue.add(inputs, outputs) };
        let token = match added {
            Ok(token) => token,
            Err(_) => {
                if platform_memory::cancel_empty_request().is_err() {
                    self.quarantine(protocol(stage));
                }
                return Err(protocol(stage));
            }
        };
        if platform_memory::publish_request().is_err() {
            self.quarantine(protocol(stage));
        }
        self.requests += 1;
        self.transport.notify(0);
        if let Some(hide_reset) = injected_reset
            && let Ok(mut serial) = Serial::new()
        {
            let _ = writeln!(
                serial,
                "RR:T23:INJECTION stage={stage:?} submitted=real hide_used=1 hide_reset={}",
                u8::from(hide_reset)
            );
        }
        loop {
            if let Err(reason) = wait.poll(crate::clock::now()) {
                let first = Error::new(wait_kind(reason), stage, lba);
                if self.timeout_next || !self.service_recovery {
                    crate::runtime::wait_error(reason, wait.elapsed(), "request");
                    self.quarantine(first);
                }
                if let Ok(mut serial) = Serial::new() {
                    let _ = writeln!(
                        serial,
                        "RR:T23:WAIT reason={} elapsed_ns={} stage=request",
                        reason.code(),
                        wait.elapsed()
                    );
                }
                return Err(self.recover_wait_failure(first, injected_reset.unwrap_or(false)));
            }
            // 注入只隐藏完成观察；真实请求已经发布 / notify，设备可能仍会写 DMA。
            if !self.timeout_next && injected_reset.is_none() {
                if let Some(used) = self.queue.peek_used() {
                    if used != token {
                        self.quarantine(Error::new(Kind::Protocol, Stage::Complete, lba));
                    }
                    break;
                }
                if self
                    .transport
                    .get_status()
                    .intersects(DeviceStatus::DEVICE_NEEDS_RESET | DeviceStatus::FAILED)
                {
                    self.quarantine(Error::new(Kind::Protocol, stage, lba));
                }
            }
            core::hint::spin_loop();
        }
        if platform_memory::complete_request().is_err() {
            self.quarantine(protocol(Stage::Complete));
        }
        // SAFETY: acquire used.idx 已表明唯一请求完成，token 匹配；原始 slice 与 add 完全相同。
        let length = unsafe { self.queue.pop_used(token, inputs, outputs) };
        let length = match length {
            Ok(length) => length,
            Err(_) => self.quarantine(protocol(Stage::Complete)),
        };
        platform_memory::finish_request().map_err(|_| protocol(Stage::Complete))?;
        Ok(length)
    }
    fn response(
        status: u8,
        used: u32,
        expected: usize,
        stage: Stage,
        lba: u64,
    ) -> Result<(), Error> {
        let kind = match status {
            0 if used as usize == expected => return Ok(()),
            0 => Kind::Protocol,
            1 => Kind::Io,
            2 => Kind::Unsupported,
            _ => Kind::Protocol,
        };
        Err(Error::new(kind, stage, lba))
    }
    fn quarantine(&mut self, error: Error) -> ! {
        self.stopped = true;
        // 不返回到借用方，也不执行 queue / transport Drop。故障不意味着 DMA 已停止。
        // 原缓冲、bounce、queue 保留；设备不再接新请求，整个 guest 随后受控 halt。
        if let Ok(mut serial) = Serial::new() {
            match platform_memory::quarantine_request() {
                Ok(q) => {
                    let _ = writeln!(
                        serial,
                        "RR:T04:QUARANTINE shares={} allocations={} release_rejected={} allocation_rejected={} reused=0",
                        q.shares,
                        q.allocations,
                        u8::from(q.release_rejected),
                        u8::from(q.allocation_rejected)
                    );
                }
                Err(reason) => {
                    let _ = writeln!(serial, "RR:T04:QUARANTINE_ERROR reason={reason}");
                }
            }
            let _ = writeln!(
                serial,
                "RR:T04:FAIL code={} stage={:?} sector={} completed_bytes={} partial_effect=unknown",
                error.kind.code(),
                error.stage,
                error.sector,
                error.completed_bytes
            );
            if self.deadline_test {
                let _ = writeln!(
                    serial,
                    "RR:T06:FAIL code={} stage=request",
                    error.kind.code()
                );
            }
        }
        crate::halt()
    }
    fn recover_wait_failure(&mut self, first: Error, hide_reset_confirmation: bool) -> Error {
        self.stopped = true;
        let quarantine = platform_memory::quarantine_request().unwrap_or_else(|reason| {
            crate::interrupts::fatal(format_args!(
                "RR:T23:FAIL first={} stage=quarantine reason={reason}\n",
                first.kind.code()
            ))
        });
        if let Ok(mut serial) = Serial::new() {
            let _ = writeln!(
                serial,
                "RR:T23:QUARANTINE first={} stage={:?} shares={} allocations={} release_rejected={} allocation_rejected={}",
                first.kind.code(),
                first.stage,
                quarantine.shares,
                quarantine.allocations,
                u8::from(quarantine.release_rejected),
                u8::from(quarantine.allocation_rejected)
            );
        }
        if let Err(reset) = self.reset_device(hide_reset_confirmation) {
            crate::interrupts::fatal(format_args!(
                "RR:T23:HALTED first={} stage=reset reason={} allocations_retained={} shares_retained={}\n",
                first.kind.code(),
                reset.kind.code(),
                quarantine.allocations,
                quarantine.shares
            ));
        }
        // SAFETY: reset_device 确认状态读回为零且关闭了 bus master。请求帧仍保留原始所有权。
        if let Err(reason) = unsafe { platform_memory::discard_reset_request() } {
            crate::interrupts::fatal(format_args!(
                "RR:T23:FAIL first={} stage=discard reason={reason}\n",
                first.kind.code()
            ));
        }
        self.release_stopped_queue();
        let (allocations, shares) = platform_memory::allocations();
        if allocations != 0 || shares != 0 {
            crate::interrupts::fatal(format_args!(
                "RR:T23:FAIL first={} stage=release allocations={allocations} shares={shares}\n",
                first.kind.code()
            ));
        }
        if let Ok(mut serial) = Serial::new() {
            let _ = writeln!(
                serial,
                "RR:T23:OFFLINE first={} reset=confirmed bus_master=0 allocations={allocations} shares={shares} copy_back=0",
                first.kind.code()
            );
        }
        first
    }

    pub fn stop(&mut self) -> Result<(), Error> {
        if self.stopped {
            return Err(Error::new(Kind::Offline, Stage::Reset, 0));
        }
        self.stopped = true;
        self.reset_device(false)?;
        platform_memory::device_stopped().map_err(|_| protocol(Stage::Reset))?;
        self.release_stopped_queue();
        if platform_memory::allocations() != (0, 0) {
            return Err(protocol(Stage::Reset));
        }
        Ok(())
    }

    fn reset_device(&mut self, hide_confirmation: bool) -> Result<(), Error> {
        let start = crate::clock::now().map_err(|_| Error::new(Kind::Clock, Stage::Reset, 0))?;
        let mut wait = Wait::new(start, RESET_NS, RESET_POLLS)
            .map_err(|_| Error::new(Kind::Clock, Stage::Reset, 0))?;
        self.transport.set_status(DeviceStatus::empty());
        loop {
            if let Err(reason) = wait.poll(crate::clock::now()) {
                if let Ok(mut serial) = Serial::new() {
                    let _ = writeln!(
                        serial,
                        "RR:T23:WAIT reason={} elapsed_ns={} stage=reset",
                        reason.code(),
                        wait.elapsed()
                    );
                }
                return Err(Error::new(wait_kind(reason), Stage::Reset, 0));
            }
            if self.transport.get_status().is_empty() && !hide_confirmation {
                pci::bus_master(self.bdf, false).map_err(|_| protocol(Stage::Reset))?;
                return Ok(());
            }
            core::hint::spin_loop();
        }
    }

    fn release_stopped_queue(&mut self) {
        // SAFETY: 两条调用路径都已确认硬件停止、关闭 bus master，且 HAL 已注销请求和设备。
        // 此处唯一释放队列。PciTransport 保留，避免无界 Drop 和重复 MMIO claim。
        unsafe { ManuallyDrop::drop(&mut self.queue) };
    }
}
fn wait_kind(reason: WaitError) -> Kind {
    match reason {
        WaitError::Deadline => Kind::Timeout,
        WaitError::PollBudgetExhausted => Kind::PollBudgetExhausted,
        WaitError::Clock(_) => Kind::Clock,
    }
}
impl radishroot_kernel::storage::block::Quiesce for Driver {
    fn stop(&mut self) -> Result<(), Error> {
        Driver::stop(self)
    }
}
impl BlockDevice for Driver {
    fn info(&self) -> Info {
        self.info
    }
    fn read_blocks(&mut self, lba: u64, bytes: &mut [u8]) -> Result<(), Error> {
        block::validate(self.info, lba, bytes.len(), false)?;
        let header = self.header(0, lba);
        let mut status = [0xffu8];
        let expected = bytes.len() + 1;
        let used = self.request(&[&header], &mut [bytes, &mut status], Stage::Read, lba)?;
        Self::response(status[0], used, expected, Stage::Read, lba)
    }
    fn write_blocks(&mut self, lba: u64, bytes: &[u8]) -> Result<(), Error> {
        block::validate(self.info, lba, bytes.len(), true)?;
        let header = self.header(1, lba);
        let mut status = [0xffu8];
        let used = self.request(&[&header, bytes], &mut [&mut status], Stage::Write, lba)?;
        Self::response(status[0], used, 1, Stage::Write, lba)
    }
    fn flush(&mut self) -> Result<(), Error> {
        if !self.info.flush {
            return Err(Error::new(Kind::FlushUnsupported, Stage::Flush, 0));
        }
        let header = self.header(4, 0);
        let mut status = [0xffu8];
        let used = self.request(&[&header], &mut [&mut status], Stage::Flush, 0)?;
        Self::response(status[0], used, 1, Stage::Flush, 0)?;
        self.flushes += 1;
        Ok(())
    }
}
