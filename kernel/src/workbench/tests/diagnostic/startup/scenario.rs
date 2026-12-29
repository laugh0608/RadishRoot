//! 先从文件区导出，在两个入口分别打开详情，关机被拒后再按完整身份查询。
use super::{
    Case,
    Step::{self, *},
};

pub const STEPS: &[Step] = &[
    Click(342, 140),
    Type("startup.json"),
    Check("startup-target", "DialogInput", 0),
    Enter,
    Check("startup-denied", "Files", 1),
    Click(27, 687),
    Park,
    Check("startup-file", "CloseDetails", 1),
    Escape,
    Check("startup-closed", "Input", 1),
    Click(572, 119),
    Park,
    Check("startup-terminal", "CloseDetails", 1),
    Escape,
    ExplainFirst,
    Enter,
    Check("startup-export", "Input", 2),
    Type("shutdown"),
    Enter,
    Check("startup-blocked", "Input", 3),
    Type("volumes | select read_only,mount_state,failure_operation"),
    Enter,
    Check("startup-volume", "Input", 4),
    Type("operations"),
    Enter,
    Check("startup-history", "Input", 5),
    ExplainStartup,
    Enter,
    Check("startup-original", "Input", 6),
];

pub fn probes(case: Case, name: &str) -> &'static [(usize, usize, &'static str)] {
    match name {
        "workbench-initial" | "startup-original" if case == Case::NoVolume => {
            &[(12, 36, "/data  UNAVAILABLE  GPT layout unverified")]
        }
        "workbench-initial" | "startup-original" => &[(12, 36, "/data  Offline  WRITES BLOCKED")],
        "startup-target" => &[
            (280, 314, "Export diagnostics to"),
            (280, 336, "/data/startup.json"),
        ],
        "startup-denied" if case == Case::NoVolume => &[(16, 680, "Offline. Startup details")],
        "startup-denied" => &[(16, 680, "Offline (Validate)  Details")],
        "startup-file" if case == Case::NoVolume => &[
            (16, 536, "Failed at Mount"),
            (16, 560, "Last completed: Validate"),
            (16, 584, "Target: /data"),
            (16, 608, "Error: Corrupt"),
        ],
        "startup-file" | "startup-terminal" => &[
            (16, 536, "Failed at Validate"),
            (16, 560, "Target: /data/startup.json"),
            (16, 584, "Error: Offline"),
        ],
        _ => &[],
    }
}
