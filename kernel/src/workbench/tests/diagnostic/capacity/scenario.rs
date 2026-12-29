//! COM1 和图形终端有各自的命令历史，共享操作编号。检查点计数是累计提交数。
use super::Step::{self, *};
pub const KEEP: &[u8] = b"A2-protected-before-sampling";
// 259 次预载使服务淘汰 5 条，独立于图形结果累计淘汰 3 条和串口命令淘汰 160 条。
pub const LOAD: usize = 259;
pub const INVALID: &str = "ls /";
pub const NEXT: u64 = 262;
pub const PAD: core::ops::RangeInclusive<u64> = 4..=16;

pub const STEPS: &[Step] = &[
    Click(342, 140),
    Type("keep.json"),
    Check("hc-target", "DialogInput", 0),
    Enter,
    Check("hc-file", "Files", 1),
    Click(450, 688),
    Park,
    Type("diagnose export focus.json "),
    OperationId(5),
    Enter,
    Check("hc-evicted", "Input", 2),
    Type("diagnose export focus.json "),
    OperationId(NEXT),
    Enter,
    Check("hc-unavailable", "Input", 3),
    FillResults,
    Check("hc-full", "Input", 16),
    Type("diagnose export --overwrite keep.json "),
    OperationId(NEXT - 1),
    Enter,
    Check("hc-retained", "Input", 17),
    Type("operations"),
    EnterLarge,
    Check("hc-operations", "Input", 18),
    Type("history"),
    Enter,
    Check("hc-history", "Input", 19),
];

pub fn probes(name: &str) -> &'static [(usize, usize, &'static str)] {
    match name {
        "workbench-initial" | "hc-history" => &[(12, 36, "/data  Ready  WRITABLE")],
        "hc-target" => &[
            (280, 314, "Export diagnostics to"),
            (280, 336, "/data/keep.json"),
        ],
        "hc-file" => &[
            (16, 680, "Resource limit. No write."),
            (421, 176, "FAILED ResourceLimit. Results evicted: 0"),
        ],
        "hc-evicted" => &[(421, 200, "Operation record evicted. Records evicted: 5")],
        "hc-unavailable" => &[(421, 200, "Operation ID does not exist in this boot.")],
        "hc-retained" => &[(421, 200, "FAILED ResourceLimit. Results evicted: 1")],
        _ => &[],
    }
}
