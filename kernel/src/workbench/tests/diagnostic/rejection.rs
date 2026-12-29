//! 文件区拒绝场景。宿主与来宾复用输入和观察点，关机方式各自验证。
#[path = "file_sync/scenario.rs"]
pub mod file_sync;
#[path = "readonly/scenario.rs"]
pub mod readonly;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Case {
    FileSync,
    ReadOnly,
}

#[derive(Clone, Copy)]
pub enum Step {
    Click(u16, u16),
    Park,
    Type(&'static str),
    Enter,
    Escape,
    ExplainFirst,
    Check(&'static str, &'static str, usize),
}

impl Case {
    pub fn steps(self) -> &'static [Step] {
        match self {
            Self::FileSync => file_sync::STEPS,
            Self::ReadOnly => readonly::STEPS,
        }
    }
    pub fn prefix(self) -> &'static str {
        match self {
            Self::FileSync => "FS:",
            Self::ReadOnly => "RO:",
        }
    }
    pub fn probes(self, name: &str) -> &'static [(usize, usize, &'static str)] {
        match self {
            Self::FileSync => file_sync::probes(name),
            Self::ReadOnly => readonly::probes(name),
        }
    }
}

// 固定预期颜色；同一画面中标题与拒绝提示使用不同前景色。
pub fn ink(name: &str, y: usize) -> [u8; 3] {
    match (name, y) {
        ("fs-failed" | "fs-offline" | "ro-denied", 680) | (_, 60) => [161, 44, 42],
        (_, 36) => [91, 108, 99],
        _ => [32, 47, 42],
    }
}

pub fn columns(text: &str) -> usize {
    text.len() + if text == file_sync::BYTES { 5 } else { 0 }
}
