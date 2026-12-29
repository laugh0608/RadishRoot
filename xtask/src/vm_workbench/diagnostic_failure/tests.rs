use super::*;

const BOOT: &str = "01010101010101010101010101010101";
const LOG: &str = "\
RR:T10:INJECTION stage=FileSync mechanism=adapter-once
RR:T08:DEFAULT entries=1 more=0 readonly=0 generation=0 operation=1 boot_id=01010101010101010101010101010101
RR:T07:ENTER case=t10-file-sync
RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=1
RR:T11:ITEM query=2 name=6b6565702e6a736f6e
RR:T11:PAGE query=4 generation=1 source=3 update=failed ok=0
";

#[test]
fn requires_one_injection_and_exact_failed_refresh_without_power_request() {
    injection(LOG, BOOT).unwrap();
    assert!(injection(LOG, "02020202020202020202020202020202").is_err());
    for line in LOG.lines() {
        assert!(injection(&LOG.replace(line, ""), BOOT).is_err());
        assert!(injection(&format!("{LOG}{line}\n"), BOOT).is_err());
    }
    for (old, new) in [
        ("t10-file-sync", "normal"),
        ("FileSync", "Write"),
        ("readonly=0", "readonly=1"),
        ("6b656570", "6c656570"),
        ("source=3", "source=5"),
        ("query=4", "query=6"),
        ("failed ok=0", "refreshed ok=1"),
    ] {
        assert!(injection(&LOG.replace(old, new), BOOT).is_err());
    }
    for extra in [
        "RR:T12:PREPARED action=Shutdown",
        "RR:T12:STOP reset=confirmed",
        "RR:T12:REQUEST action=Shutdown",
        "RR:CONSOLE:REPLY {}",
    ] {
        assert!(injection(&format!("{LOG}{extra}\n"), BOOT).is_err());
    }
}

#[test]
fn rejects_stale_or_unsettled_frames() {
    let frame = "RR:T10:FRAME generation=4 focus=CloseDetails results=1 details=1 entries=0 list_ok=0 list_generation=1 update=failed change=3 pending=0 left=0 power=running button_releases=2 evicted=0 resets=0";
    let cp = shared::checkpoints(CASE)
        .find(|c| c.name == "fs-detail")
        .unwrap();
    assert!(cp.matches(frame).unwrap());
    for (old, new) in [
        ("CloseDetails", "Input"),
        ("results=1", "results=3"),
        ("change=3", "change=5"),
        ("list_generation=1", "list_generation=2"),
        ("failed", "idle"),
        ("power=running", "power=prepared"),
        ("button_releases=2", "button_releases=1"),
        ("pending=0", "pending=1"),
        ("left=0", "left=1"),
        ("evicted=0", "evicted=1"),
        ("resets=0", "resets=1"),
    ] {
        assert!(!cp.matches(&frame.replace(old, new)).unwrap());
    }
    assert!(cp.matches(&frame.replace("change=3", "")).is_err());
}

#[test]
fn detail_and_terminal_channels_are_distinct() {
    let replies =
        "RR:T10:REPLY {}\nRR:T10:DETAIL {}\nRR:T10:REPLY {}\nRR:T10:REPLY {}\nRR:T10:DETAIL {}\n";
    assert_eq!(trace::read(replies, "RR:T10:").unwrap().len(), 5);
    for changed in [
        replies.replacen("DETAIL", "REPLY", 1),
        replies.replacen("REPLY", "DETAIL", 1),
        replies.replacen("{}", "{", 1),
        replies.replace("DETAIL", "REPLY"),
    ] {
        assert!(trace::read(&changed, "RR:T10:").is_err());
    }
}
