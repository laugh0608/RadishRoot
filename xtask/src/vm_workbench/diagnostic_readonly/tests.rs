use super::*;

#[test]
fn input_identity_includes_invalid_characters_escape_and_pointer_cancel() {
    let boot = shared::HOST_BOOT;
    let log = shared::expected_input(CASE, boot)
        .iter()
        .map(|e| format!("RR:T10:STEP {e}\n"))
        .collect::<String>();
    shared::input(CASE, &log, boot).unwrap();
    for (a, b) in [
        ("text 58", "text 59"),
        ("text 32", "text 65"),
        ("key escape 0 0", "key enter 0 0"),
        ("button 0", "button 1"),
    ] {
        assert!(shared::input(CASE, &log.replacen(a, b, 1), boot).is_err());
    }
    assert!(shared::input(CASE, &log, "02020202020202020202020202020202").is_err());
}

#[test]
fn startup_requires_a_single_readonly_listing_without_injection() {
    let boot = shared::HOST_BOOT;
    let log = format!(
        "RR:T08:DEFAULT entries=1 more=0 readonly=1 generation=0 operation=1 boot_id={boot}\n\
        RR:T07:ENTER case=normal\nRR:T11:PAGE query=2 generation=0 source=0 update=idle ok=1\n\
        RR:T11:ITEM query=2 name=6b6565702e6a736f6e\n"
    );
    startup(&log, boot).unwrap();
    for (a, b) in [
        ("readonly=1", "readonly=0"),
        ("normal", "t10-file-sync"),
        ("6b656570", "6c656570"),
        ("query=2", "query=3"),
    ] {
        assert!(startup(&log.replace(a, b), boot).is_err());
    }
    for line in log
        .lines()
        .chain(["RR:T10:INJECTION stage=FileSync", "RR:CONSOLE:REPLY {}"])
    {
        assert!(startup(&format!("{log}{line}\n"), boot).is_err());
    }
}

#[test]
fn both_whole_disks_and_the_unique_seed_path_are_required() {
    unchanged("source", "source", "seeded", "seeded").unwrap();
    assert!(unchanged("source", "altered", "seeded", "seeded").is_err());
    assert!(unchanged("source", "source", "seeded", "altered").is_err());
    assert!(unchanged("source", "source", "source", "source").is_err());
    listing("::/keep.json\n").unwrap();
    for paths in [
        "",
        "::/keep.json\n::/keep.json\n",
        "::/keep.json\n::/readonly.json\n",
    ] {
        assert!(listing(paths).is_err());
    }
}

#[test]
fn invalid_dialog_and_pointer_cancel_require_stable_state() {
    let invalid = "RR:T10:FRAME focus=DialogInput notice=InputInvalid results=0 details=0 entries=1 list_ok=1 list_generation=0 update=idle change=0 pending=0 left=0 power=running button_releases=1 evicted=0 resets=0";
    let cp = |name| shared::checkpoints(CASE).find(|c| c.name == name).unwrap();
    let empty = cp("ro-invalid-empty");
    assert!(empty.matches(invalid).unwrap());
    for (old, new) in [
        ("InputInvalid", "Ready"),
        ("results=0", "results=1"),
        ("change=0", "change=3"),
        ("pending=0", "pending=1"),
        ("DialogInput", "Files"),
    ] {
        assert!(!empty.matches(&invalid.replace(old, new)).unwrap());
    }
    let dismissed = invalid
        .replace("DialogInput", "Files")
        .replace("InputInvalid", "Ready");
    let cancel = cp("ro-cancelled");
    assert!(
        cancel
            .matches(&dismissed.replace("button_releases=1", "button_releases=9"))
            .unwrap()
    );
    assert!(
        !cancel
            .matches(&dismissed.replace("button_releases=1", "button_releases=8"))
            .unwrap()
    );
    assert_eq!(shared::checkpoints(CASE).count(), 18);
    assert_eq!(
        shared::checkpoints(CASE)
            .filter(|c| c.name.starts_with("ro-invalid-"))
            .count(),
        7
    );
}
