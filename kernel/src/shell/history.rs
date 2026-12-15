//! 单会话的命令原文和 ID。固定槽允许两端分别保留一百条满长输入。
use super::LINE_BYTES;
use alloc::{boxed::Box, collections::TryReserveError, string::String, vec::Vec};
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

    pub(crate) fn snapshot_bytes(&self) -> usize {
        self.body_bytes() + self.count * size_of::<Index>()
    }

    fn body_bytes(&self) -> usize {
        self.lengths.iter().map(|n| usize::from(*n)).sum()
    }

    pub fn snapshot(&self) -> Result<HistoryRows<'static>, TryReserveError> {
        let mut body = String::new();
        let mut index = Vec::new();
        body.try_reserve_exact(self.body_bytes())?;
        index.try_reserve_exact(self.count)?;
        for i in 0..self.count {
            let (id, line) = self.get(i).expect("retained history entry");
            body.push_str(line);
            index.push(Index {
                id,
                end: body.len() as u32,
            });
        }
        Ok(HistoryRows::Snapshot(Snapshot {
            body,
            index,
            evicted: self.evicted,
        }))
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

struct Index {
    id: u64,
    end: u32,
}

/// 正文连续存放，各行用结束偏移寻址，保留空格、引号和标量边界。
pub struct Snapshot {
    body: String,
    index: Vec<Index>,
    evicted: u64,
}
const _: () = assert!(size_of::<Snapshot>() + ENTRIES * size_of::<Index>() <= 4096);

/// 串口在本次执行的借用内输出。工作台持有独立快照，后续提交可复用原槽。
pub enum HistoryRows<'a> {
    Session(&'a History),
    Snapshot(Snapshot),
}

impl HistoryRows<'_> {
    pub fn evicted(&self) -> u64 {
        match self {
            Self::Session(history) => history.evicted(),
            Self::Snapshot(snapshot) => snapshot.evicted,
        }
    }

    pub fn entries(&self) -> impl ExactSizeIterator<Item = (u64, &str)> {
        let count = match self {
            Self::Session(history) => history.len(),
            Self::Snapshot(snapshot) => snapshot.index.len(),
        };
        (0..count).map(|i| match self {
            Self::Session(history) => history.get(i).expect("retained history entry"),
            Self::Snapshot(snapshot) => {
                let start = if i == 0 {
                    0
                } else {
                    snapshot.index[i - 1].end as usize
                };
                let entry = &snapshot.index[i];
                (entry.id, &snapshot.body[start..entry.end as usize])
            }
        })
    }

    pub(crate) fn allocated_bytes(&self) -> usize {
        match self {
            Self::Session(_) => 0,
            Self::Snapshot(s) => s.body.capacity() + s.index.capacity() * size_of::<Index>(),
        }
    }
}
