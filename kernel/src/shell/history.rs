//! 单会话的命令原文和 ID。固定槽允许两端分别保留一百条满长输入。
use super::LINE_BYTES;
use alloc::boxed::Box;
use core::borrow::BorrowMut;

pub const ENTRIES: usize = 100;
pub type HistoryMemory = Box<dyn BorrowMut<History>>;

// 正文占前 100 页，其余状态共用最后一页。全零是合法的空历史。
#[repr(C, align(4096))]
pub struct History {
    lines: [[u8; LINE_BYTES]; ENTRIES],
    ids: [u64; ENTRIES],
    lengths: [u16; ENTRIES],
    first: usize,
    count: usize,
    evicted: u64,
}

const _: () = assert!(size_of::<History>() == 101 * 4096);

impl History {
    #[cfg(not(target_os = "none"))]
    pub fn host_memory() -> HistoryMemory {
        // SAFETY: 所有字段仅含整数，零值表示空环。直接初始化宿主存储，不经过栈。
        unsafe { Box::<Self>::new_zeroed().assume_init() }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn evicted(&self) -> u64 {
        self.evicted
    }

    /// 按最旧至最新读取；返回的原文借用结束后才能覆盖槽位。
    pub fn get(&self, index: usize) -> Option<(u64, &str)> {
        if index >= self.count {
            return None;
        }
        let slot = (self.first + index) % ENTRIES;
        let bytes = &self.lines[slot][..usize::from(self.lengths[slot])];
        Some((
            self.ids[slot],
            core::str::from_utf8(bytes).expect("submitted UTF-8"),
        ))
    }

    pub(super) fn record(&mut self, command_id: u64, line: &str) {
        let slot = (self.first + self.count) % ENTRIES;
        self.lines[slot][..line.len()].copy_from_slice(line.as_bytes());
        self.ids[slot] = command_id;
        self.lengths[slot] = line.len() as u16;
        if self.count == ENTRIES {
            self.first = (self.first + 1) % ENTRIES;
            self.evicted = self.evicted.saturating_add(1);
        } else {
            self.count += 1;
        }
    }
}
