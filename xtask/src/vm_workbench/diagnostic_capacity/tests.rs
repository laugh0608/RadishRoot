use super::*;

#[test]
fn preload_and_graphical_histories_are_independent() {
    let bytes = recording::script();
    assert_eq!(bytes.len(), 1303);
    assert_eq!(
        bytes,
        [b"ls /\r".repeat(259), b"history\r".to_vec()].concat()
    );
    assert!(trace::console(&[], shared::HOST_BOOT).is_err());
    assert!(trace::check(&[], &[], shared::HOST_BOOT).is_err());
}

#[test]
fn saturated_result_count_cannot_reuse_a_previous_frame() {
    let frame = "RR:T10:FRAME focus=Input notice=Ready results=16 details=0 entries=1 list_ok=1 list_generation=0 update=idle change=0 pending=0 left=0 power=running button_releases=2 evicted=1 resets=0";
    let cp = |name| shared::checkpoints(CASE).find(|c| c.name == name).unwrap();
    assert!(cp("hc-retained").matches(frame).unwrap());
    for other in ["hc-full", "hc-operations", "hc-history"] {
        assert!(!cp(other).matches(frame).unwrap());
    }
    for (old, new) in [
        ("evicted=1", "evicted=5"),
        ("list_generation=0", "list_generation=1"),
        ("pending=0", "pending=1"),
        ("details=0", "details=1"),
    ] {
        assert!(!cp("hc-retained").matches(&frame.replace(old, new)).unwrap());
    }
}

#[test]
fn screenshots_must_follow_their_own_commands_after_prefill() {
    let mut log = String::new();
    let mut snaps = vec![];
    let mut seen = 0;
    for (cp, count) in shared::checkpoints(CASE).zip([0, 0, 1, 2, 3, 16, 17, 18, 19]) {
        for _ in seen..count {
            log.push_str("RR:T10:REPLY {}\n");
        }
        let frame = format!("frame {}", cp.name);
        log.push_str(&frame);
        log.push('\n');
        snaps.push(Snapshot {
            name: cp.name.into(),
            frame,
            path: Default::default(),
        });
        if snaps.len() == 1 {
            for seq in 1..=1303 {
                log.push_str(&format!("RR:CONSOLE:INPUT seq={seq}\n"));
            }
            log.push_str("RR:T10:STEP button 1\n");
        }
        seen = count;
    }
    log.push_str("RR:T10:REPLY {}\n");
    recording::order(&log, &snaps).unwrap();
    let late = "RR:CONSOLE:INPUT seq=1303\nRR:T10:STEP button 1";
    let early = "RR:T10:STEP button 1\nRR:CONSOLE:INPUT seq=1303";
    assert!(recording::order(&log.replace(late, early), &snaps).is_err());
    assert!(
        recording::order(
            &log.replacen(
                "RR:T10:REPLY {}\nframe hc-retained",
                "frame hc-retained\nRR:T10:REPLY {}",
                1
            ),
            &snaps
        )
        .is_err()
    );
    snaps.swap(6, 7);
    assert!(recording::order(&log, &snaps).is_err());
}

#[test]
fn typed_ids_and_explicit_overwrite_must_survive_input() {
    let boot = shared::HOST_BOOT;
    let log = shared::expected_input(CASE, boot)
        .iter()
        .map(|s| format!("RR:T10:STEP {s}\n"))
        .collect::<String>();
    shared::input(CASE, &log, boot).unwrap();
    for (old, new) in [
        ("text 45", "text 46"),
        ("text 53", "text 50"),
        ("button 1", "button 0"),
    ] {
        assert!(shared::input(CASE, &log.replacen(old, new, 1), boot).is_err());
    }
    assert!(shared::input(CASE, &log, "ffffffffffffffffffffffffffffffff").is_err());
}
