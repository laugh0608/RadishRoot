use super::*;

#[test]
fn source_and_prepared_image_must_be_distinct_and_individually_unchanged() {
    unchanged("source", "source", "bad", "bad").unwrap();
    assert!(unchanged("source", "source", "source", "source").is_err());
    assert!(unchanged("source", "other", "bad", "bad").is_err());
    assert!(unchanged("source", "source", "bad", "repaired").is_err());
}

// 构造串口反例只用于检查器回归，不记作来宾证据。
const NO_GPT: &str = "RR:T04:ENTER
RR:T04:DEVICE sectors=2097152 block_size=512 readonly=1 flush=1 queue=16
RR:T04:GPT_UNMOUNTABLE code=GPT_INVALID cause=Invalid { primary: HeaderCrc, backup: HeaderCrc }
RR:T04:STOP reset=confirmed bus_master=0 allocations=0 shared=0 requests=3 flushes=0
RR:T08:DEFAULT_ERROR code=Corrupt stage=Mount cause=Gpt(Invalid { primary: HeaderCrc, backup: HeaderCrc })
RR:T08:DEFAULT entries=0 more=0 readonly=unknown generation=0 operation=1 boot_id=01010101010101010101010101010101
RR:T08:AVAILABLE generation=0 state=Unavailable
RR:T07:ENTER case=normal
RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=0
";
const BAD_FAT: &str = "RR:T04:ENTER
RR:T04:DEVICE sectors=2097152 block_size=512 readonly=0 flush=1 queue=16
RR:T04:GPT data_start=264192 data_sectors=1832927 esp_start=2048 esp_sectors=262144 degraded=0 readonly=0 disk_guid=11111111-2222-4333-8444-555555555555 data_guid=12345678-1234-4234-8234-123456789abc
RR:T04:PROTECTION bounds_rejected=6 readonly_rejected=0 submitted=0
RR:T04:READ length=512 checksum=0xabc
RR:T04:LIVE owner=file-service requests=6 flushes=0
RR:T04:READY mode=probe
RR:T08:DEFAULT_ERROR code=Corrupt stage=Mount cause=Fat(Corrupt)
RR:T08:DEFAULT entries=0 more=0 readonly=0 generation=0 operation=1 boot_id=01010101010101010101010101010101
RR:T08:AVAILABLE generation=0 state=Offline
RR:T07:ENTER case=normal
RR:T11:PAGE query=2 generation=0 source=0 update=idle ok=0
";

#[test]
fn startup_evidence_rejects_wrong_storage_and_platform_power() {
    let boot = shared::HOST_BOOT;
    for (case, good, other) in [
        (Case::NoVolume, NO_GPT, BAD_FAT),
        (Case::MountFailure, BAD_FAT, NO_GPT),
    ] {
        markers::check(case, good, boot).unwrap();
        let reject = |log: &str| assert!(markers::check(case, log, boot).is_err());
        reject(other);
        let (storage, service) = good.split_at(good.find("RR:T08:").unwrap());
        reject(&format!("{service}{storage}"));
        for line in good.lines() {
            reject(&good.replacen(line, "", 1));
            reject(&format!("{good}{line}\n"));
        }
        for (old, new) in [
            (
                if case == Case::NoVolume {
                    "readonly=1"
                } else {
                    "readonly=0"
                },
                if case == Case::NoVolume {
                    "readonly=0"
                } else {
                    "readonly=1"
                },
            ),
            ("stage=Mount", "stage=Validate"),
            ("operation=1", "operation=3"),
            ("query=2", "query=1"),
            ("ok=0", "ok=1"),
            ("case=normal", "case=t10-file-sync"),
            ("Corrupt", "Offline"),
        ] {
            reject(&good.replacen(old, new, 1));
        }
        for extra in [
            "RR:T04:READ length=512 checksum=0x123",
            "RR:T04:LIVE owner=file-service requests=6 flushes=0",
            "RR:T12:REQUEST action=Shutdown",
            "RR:T10:INJECTION stage=FileSync",
            "RR:T11:ITEM query=2 name=78",
            "RR:CONSOLE:REPLY {}",
        ] {
            reject(&format!("{good}{extra}\n"));
        }
    }
}

#[test]
fn startup_checkpoint_requires_a_failed_listing_and_running_service() {
    let state = "RR:T10:FRAME focus=Input notice=Ready results=6 details=0 entries=0 list_ok=0 list_generation=0 update=idle change=0 pending=0 left=0 power=running button_releases=3 evicted=0 resets=0";
    for case in [Case::NoVolume, Case::MountFailure] {
        let last = shared::checkpoints(case).last().unwrap();
        assert!(last.matches(state).unwrap());
        for (old, new) in [
            ("list_ok=0", "list_ok=1"),
            ("power=running", "power=failed"),
            ("results=6", "results=5"),
            ("entries=0", "entries=1"),
            ("button_releases=3", "button_releases=2"),
            ("change=0", "change=3"),
        ] {
            assert!(!last.matches(&state.replace(old, new)).unwrap());
        }
    }
}

#[test]
fn first_id_comes_from_the_correct_control_and_current_boot() {
    let boot = shared::HOST_BOOT;
    let first = format!("{boot}:1");
    let detail = serde_json::json!({"output":{"record":{"operation_id":first}}});
    let volumes = serde_json::json!({"output":{"records":[[false,"offline",first]]}});
    let log = format!(
        "RR:CONSOLE:READY boot_id={boot}\nRR:T10:REPLY {{}}\nRR:T10:DETAIL {detail}\n\
         RR:T10:DETAIL {{}}\nRR:T10:REPLY {{}}\nRR:T10:REPLY {{}}\nRR:T10:REPLY {volumes}\n"
    );
    for case in [Case::NoVolume, Case::MountFailure] {
        assert_eq!(first_id(case, &log).unwrap(), format!("{boot}:1"));
        assert!(first_id(case, &log.replace(":1\"", ":3\"")).is_err());
        assert!(
            first_id(
                case,
                &log.replacen(boot, "ffffffffffffffffffffffffffffffff", 1)
            )
            .is_err()
        );
        assert!(first_id(case, &log.replacen("DETAIL", "REPLY", 1)).is_err());
    }
    let swapped = log.replacen(":1\"", ":2\"", 1);
    assert!(first_id(Case::NoVolume, &swapped).is_err());
    assert!(first_id(Case::MountFailure, &swapped).is_ok());
}
