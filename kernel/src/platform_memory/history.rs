//! 图形和 COM1 各自独占一段 HHDM 映射的 usable RAM，无设备和中断访问。
use super::{MEMORY, pointer};
use crate::serial::Serial;
use alloc::boxed::Box;
use core::{
    borrow::{Borrow, BorrowMut},
    fmt::Write,
    ptr::NonNull,
};
use radishroot_kernel::{
    memory::frames::{Block, PAGE, Purpose},
    shell::history::{History, HistoryMemory},
};

struct HistoryPages {
    block: Block,
    data: NonNull<History>,
}

impl Borrow<History> for HistoryPages {
    fn borrow(&self) -> &History {
        // SAFETY: data 已对齐并初始化，只在所有者存活且共享借用期间读取。
        unsafe { self.data.as_ref() }
    }
}

impl BorrowMut<History> for HistoryPages {
    fn borrow_mut(&mut self) -> &mut History {
        // SAFETY: 页由本所有者独占，&mut self 排除同时读写和提前归还。
        unsafe { self.data.as_mut() }
    }
}

impl Drop for HistoryPages {
    fn drop(&mut self) {
        MEMORY
            .lock()
            .frames
            .release(self.block)
            .expect("input history ownership ledger");
    }
}

pub fn input_history(serial: &mut Serial, entry: &str) -> Result<HistoryMemory, &'static str> {
    const PAGES: usize = size_of::<History>() / PAGE as usize;
    let (allocation, hhdm) = {
        let mut memory = MEMORY.lock();
        (
            memory.frames.allocate(PAGES, 1, Purpose::InputHistory),
            memory.hhdm,
        )
    };
    let block = allocation.map_err(|error| {
        let _ = writeln!(
            serial,
            "RR:HISTORY:FAIL entry={entry} stage=frames cause={error:?}"
        );
        "HISTORY_FRAMES"
    })?;
    let data = pointer(hhdm, block.base, size_of::<History>())
        .and_then(|raw| {
            let data = raw.cast::<History>();
            data.as_ptr()
                .is_aligned()
                .then_some(data)
                .ok_or("HISTORY_ALIGNMENT")
        })
        .inspect_err(|code| {
            MEMORY
                .lock()
                .frames
                .release(block)
                .expect("new input history block");
            let _ = writeln!(
                serial,
                "RR:HISTORY:FAIL entry={entry} stage=mapping cause={code}"
            );
        })?;
    // SAFETY: 页数覆盖完整 History，HHDM 映射在内核生命周期内有效；地址对齐已核对。
    // 全零是此纯整数字段结构的空状态；当前没有引用、别名、IRQ 或 DMA 访问。
    unsafe {
        data.as_ptr().write_bytes(0, 1);
    }
    // 小所有者分配失败会 drop HistoryPages，归还上面已取得的物理帧。
    let owner = Box::try_new(HistoryPages { block, data }).map_err(|_| {
        let _ = writeln!(
            serial,
            "RR:HISTORY:FAIL entry={entry} stage=owner cause=heap"
        );
        "HISTORY_OWNER"
    })?;
    writeln!(serial, "RR:HISTORY:ALLOC entry={entry} pages={PAGES}").map_err(|_| "SERIAL")?;
    Ok(owner)
}
