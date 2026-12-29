//! 宿主与 xtask 共用的输入和独立观察点，固定 1024×768 双面板。
pub const KEEP: &[u8] = b"A2-FileSync-preserve-this";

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

use Step::*;

pub const STEPS: &[Step] = &[
    Click(342, 140),
    Type("failed.json"),
    Check("fs-target", "DialogInput", 0),
    Enter,
    Check("fs-failed", "Files", 1),
    Click(27, 687),
    Park,
    Check("fs-detail", "CloseDetails", 1),
    Escape,
    Check("fs-closed", "Input", 1),
    ExplainFirst,
    Enter,
    Check("fs-explain", "Input", 2),
    Click(342, 140),
    Type("/data/offline.json"),
    Check("fs-retry", "DialogInput", 2),
    Enter,
    Check("fs-offline", "Files", 3),
    Click(27, 687),
    Park,
    Check("fs-offline-detail", "CloseDetails", 3),
    Escape,
    Type("shutdown"),
    Enter,
    Check("fs-blocked", "Input", 4),
    Type("volumes | select mount_state,failure_operation"),
    Enter,
    Check("fs-volume", "Input", 5),
    Type("operations"),
    Enter,
    Check("fs-history", "Input", 6),
    ExplainFirst,
    Enter,
    Check("fs-original", "Input", 7),
];

// 预期字形位置不从当前布局反推。每个区域按 10×20 字格逐格核对。
pub const BYTES: &str = "Bytes accepted: ";
pub fn probes(name: &str) -> &'static [(usize, usize, &'static str)] {
    match name {
        "fs-target" => &[(280, 336, "/data/failed.json")],
        "fs-retry" => &[(280, 336, "/data/offline.json")],
        "fs-failed" => &[(16, 680, "Io (FileSync)  Details")],
        "fs-offline" => &[(16, 680, "Offline (Validate)  Details")],
        "fs-detail" => &[
            (16, 536, "Failed at FileSync"),
            (16, 560, "Last completed: Write"),
            (16, 584, "Target: /data/failed.json"),
            (16, 608, BYTES),
            (16, 632, "Target state: unknown"),
            (16, 656, "Create step completed."),
            (16, 680, "Persistence: unknown"),
            (16, 704, "Error: Io"),
        ],
        "fs-offline-detail" => &[
            (16, 536, "Failed at Validate"),
            (16, 560, "Target: /data/offline.json"),
            (16, 584, "Error: Offline"),
        ],
        _ => &[],
    }
}

pub fn columns(text: &str) -> usize {
    text.len() + if text == BYTES { 5 } else { 0 }
}
