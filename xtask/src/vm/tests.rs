use super::*;

#[test]
fn diagnostic_capacity_uses_plain_boot_and_natural_exit_outside_history_cases() {
    let action = Action::TestWorkbenchDiagnosticCapacity { vm: true };
    let mode = diagnostic_capacity::MODE;
    assert!(!initial_boot_test(&action));
    assert_eq!(initial_mode(&action), "");
    assert_ne!(mode, initial_mode(&action));
    assert!(!diagnostic_host_stop(mode));
    assert!(!crate::vm_workbench::history::is_case(mode));
    assert_ne!(mode, diagnostic_readonly::MODE);
    assert_ne!(mode, crate::vm_workbench::diagnostic_export::MODE);
}

#[test]
fn diagnostic_startup_uses_plain_boot_and_stops_only_after_observation() {
    let action = Action::TestWorkbenchDiagnosticStartup { vm: true };
    assert!(!initial_boot_test(&action));
    assert_eq!(initial_mode(&action), "");
    let modes = [
        diagnostic_startup::NO_VOLUME,
        diagnostic_startup::MOUNT_FAILURE,
    ];
    assert_ne!(modes[0], modes[1]);
    for mode in modes {
        assert!(diagnostic_startup::is_case(mode));
        assert!(diagnostic_host_stop(mode));
        assert_ne!(mode, diagnostic_failure::MODE);
    }
    assert!(diagnostic_host_stop(diagnostic_failure::MODE));
    for other in [
        "",
        diagnostic_readonly::MODE,
        crate::vm_workbench::diagnostic_export::MODE,
        diagnostic_failure::FAULT,
    ] {
        assert!(!diagnostic_host_stop(other));
    }
}

#[test]
fn diagnostic_failure_injects_file_sync_only_in_the_selected_guest() {
    let guest = Action::TestWorkbenchDiagnosticFailure { vm: true };
    assert!(initial_boot_test(&guest));
    assert_eq!(initial_mode(&guest), "t10-file-sync");
    assert_ne!(diagnostic_failure::MODE, initial_mode(&guest));
    for ordinary in [
        Action::TestWorkbenchDiagnosticFailure { vm: false },
        Action::TestWorkbenchDiagnosticExport { vm: true },
        Action::TestWorkbenchWriteFailures,
        Action::TestVm,
    ] {
        assert!(!initial_boot_test(&ordinary));
        assert_eq!(initial_mode(&ordinary), "");
    }
}

#[test]
fn diagnostic_readonly_uses_a_distinct_scenario_without_fault_injection() {
    let guest = Action::TestWorkbenchDiagnosticReadOnly { vm: true };
    assert!(!initial_boot_test(&guest));
    assert_eq!(initial_mode(&guest), "");
    assert_ne!(diagnostic_readonly::MODE, initial_mode(&guest));
    assert_ne!(diagnostic_readonly::MODE, diagnostic_failure::MODE);
    assert_ne!(
        diagnostic_readonly::MODE,
        crate::vm_workbench::diagnostic_export::MODE
    );
}

#[test]
fn workbench_export_uses_the_regular_kernel_unlike_injected_diagnostics() {
    assert!(!initial_boot_test(&Action::TestWorkbenchDiagnosticExport {
        vm: true
    }));
    assert!(initial_boot_test(&Action::TestDiagnosticVm));
    assert!(initial_boot_test(&Action::TestWorkbenchLayout));
    assert!(initial_boot_test(&Action::TestGraphicsCases(vec![
        "t07-redraw"
    ])));
    assert!(!initial_boot_test(&Action::TestVm));
}

#[test]
fn full_summary_tracks_the_extra_diagnostic_boot_and_its_two_disks() {
    // 旧候选的资源数加上一例 t09-diagnostic，仅验证摘要，不代表执行过来宾。
    let mut usage = process::VmResources {
        starts: 77,
        boot_images: 68,
        data_clones: 37,
    };
    assert!(
        full_suite_summary(&usage).starts_with(
            "T02-T12 complete: 77 VM starts; boot_or_source_images=68 data_clones=37;"
        )
    );
    usage.starts += 1;
    usage.boot_images += 1;
    usage.data_clones += 1;
    assert!(
        full_suite_summary(&usage).starts_with(
            "T02-T12 complete: 78 VM starts; boot_or_source_images=69 data_clones=38;"
        )
    );
}

const GOOD: &str = concat!(
    "firmware output\n",
    "RR:T02:ENTER\n",
    "RR:T02:MEM index=0 base=0x1000 length=0x1000 kind=0\n",
    "RR:T02:MEM index=1 base=0x2000 length=0x1000 kind=6\n",
    "RR:T02:MEM index=2 base=0xe0000000 length=0x300000 kind=7\n",
    "RR:T02:KERNEL physical=0x2000 length=0x1000 virtual=0xffffffff80000000\n",
    "RR:T02:FB physical=0xe0000000 width=1024 height=768 pitch=4096 bpp=32\n",
    "RR:T02:MEMORY entries=3 usable=4096 reclaim=none\n",
    "RR:T02:READY revision=6\n",
);
#[test]
fn validates_facts_and_rejects_false_success() {
    assert!(validate(GOOD, "").is_ok());
    for bad in [
        GOOD.replace("usable=4096", "usable=8192"),
        GOOD.replace("kind=6", "kind=0"),
        GOOD.replace("index=1", "index=0"),
        GOOD.replace("pitch=4096", "pitch=1"),
        format!("{GOOD}RR:T02:READY revision=6\n"),
        format!("{GOOD}RR:T02:FAIL code=BOOT_PANIC stage=panic\n"),
    ] {
        assert!(validate(&bad, "").is_err());
    }
}
#[test]
fn expected_fault_requires_matching_injection_and_terminal() {
    let good = "RR:T02:ENTER\nRR:T02:INJECT case=missing-response\nRR:T02:FAIL code=BOOT_RESPONSE_MISSING stage=boot-validation\n";
    assert!(validate(good, "missing-response").is_ok());
    assert!(validate(good, "panic").is_err());
    assert!(validate(good, "").is_err());
    assert!(
        validate(
            &format!("{good}RR:T02:READY revision=6\n"),
            "missing-response"
        )
        .is_err()
    );
}
