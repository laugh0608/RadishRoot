use super::*;
use crate::{
    runtime_contract::{MemoryScope, MemoryStats},
    services::{fat::FatBackend, tests::formatted},
    storage::{BlockDevice, gpt},
};
use core::sync::atomic::{AtomicU64, Ordering};
use gpt_disk_io::gpt_disk_types::Guid;
use query::{Field, Value};

fn table(reply: Reply<'_>) -> query::Table {
    assert_eq!(reply.operation_id, None);
    let Ok(Output::Table(table)) = reply.result else {
        panic!("state table")
    };
    table
}

#[test]
fn memory_unknowns_and_live_scoped_samples_have_distinct_values() {
    static HEAP_USED: AtomicU64 = AtomicU64::new(1234);
    fn sample() -> [MemoryStats; 2] {
        [
            MemoryStats::new(32768, 16384, 4096, MemoryScope::UsableFrames).unwrap(),
            MemoryStats::new(
                1048576,
                1048576,
                HEAP_USED.load(Ordering::Relaxed),
                MemoryScope::Heap,
            )
            .unwrap(),
        ]
    }
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    let result = table(shell.execute("memory", &mut files).unwrap());
    assert_eq!(
        result.columns(),
        [
            Field::Scope,
            Field::TotalBytes,
            Field::TrackedBytes,
            Field::AllocatedBytes
        ]
    );
    for (row, scope) in result.rows().zip(["usable-frames", "heap"]) {
        assert_eq!(
            row,
            [
                Value::Text(scope.into()),
                Value::Null,
                Value::Null,
                Value::Null
            ]
        );
    }
    assert_eq!(result.rows().len(), 2);

    let mut shell = shell.with_memory_source(sample);
    let result = table(
        shell
            .execute(
                "memory | where tracked_bytes != null | select scope,allocated_bytes",
                &mut files,
            )
            .unwrap(),
    );
    assert_eq!(
        result.rows().collect::<Vec<_>>(),
        [
            &[Value::Text("usable-frames".into()), Value::Integer(4096)][..],
            &[Value::Text("heap".into()), Value::Integer(1234)][..],
        ]
    );
    HEAP_USED.store(2345, Ordering::Relaxed);
    let result = table(shell.execute("inspect memory heap", &mut files).unwrap());
    assert_eq!(
        result.rows().next(),
        Some(
            &[
                Value::Text("heap".into()),
                Value::Integer(1048576),
                Value::Integer(1048576),
                Value::Integer(2345)
            ][..]
        )
    );
    assert!(files.operations.iter().next().is_none());
    assert_eq!(files.generation(), 0);
}

#[test]
fn disk_and_volume_lookups_reuse_real_fat_facts_and_the_live_mount_state() {
    let (mut disk, mut layout) = formatted();
    layout.disk_guid = Guid::from_bytes([3; 16]);
    layout.primary_issue = Some(gpt::Issue::HeaderCrc);
    let disk_bytes = disk.info().sectors * 512;
    let volume_bytes = layout.data().1 * 512;
    let disk_id = "03".repeat(16);
    let volume_id = format!("{:032x}", u128::from_be_bytes(layout.data_guid.to_bytes()));
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    let mut shell = Shell::new();
    let result = table(shell.execute("disks", &mut files).unwrap());
    assert_eq!(
        result.rows().next(),
        Some(
            &[
                Value::Text(disk_id.clone().into()),
                Value::Text("managed-data-disk".into()),
                Value::Integer(disk_bytes),
                Value::Boolean(false),
                Value::Boolean(true),
                Value::Null
            ][..]
        )
    );
    let inspected = table(
        shell
            .execute(&format!("inspect disk {disk_id}"), &mut files)
            .unwrap(),
    );
    assert!(result.rows().eq(inspected.rows()));
    let result = table(shell.execute("volumes | select id,disk_id,capacity_bytes,read_only,flush_support,mount_state,failure_operation", &mut files).unwrap());
    let expected = [
        Value::Text(volume_id.clone().into()),
        Value::Text(disk_id.into()),
        Value::Integer(volume_bytes),
        Value::Boolean(true),
        Value::Boolean(true),
        Value::Text("unchecked".into()),
        Value::Null,
    ];
    assert_eq!(result.rows().next(), Some(&expected[..]));
    assert!(files.operations.iter().next().is_none());

    let ls = shell.execute("ls", &mut files).unwrap();
    assert!(matches!(ls.result, Ok(Output::Files(_))));
    let id = ls.operation_id.unwrap();
    let ready = table(
        shell
            .execute(&format!("inspect volume {volume_id}"), &mut files)
            .unwrap(),
    );
    assert_eq!(ready.rows().next().unwrap()[5], Value::Text("ready".into()));
    assert_eq!(
        &ready.rows().next().unwrap()[7..],
        &[Value::Text("header-crc".into()), Value::Null]
    );
    assert!(matches!(
        shell
            .execute(&format!("inspect disk {volume_id}"), &mut files)
            .unwrap()
            .result,
        Err(Error::ObjectUnavailable {
            kind: status::Kind::Disk,
            ..
        })
    ));
    let record = shell
        .execute(&format!("inspect operation {id}"), &mut files)
        .unwrap();
    assert!(
        matches!(record.result, Ok(Output::Explanation { record, .. }) if record.id == id && record.status == Status::Succeeded)
    );
    assert_eq!(files.operations.iter().count(), 1);
    assert_eq!(shell.directory().as_str(), "/data");
    let write = shell.execute("write denied.txt x", &mut files).unwrap();
    assert!(matches!(
        write.result,
        Err(Error::Service(services::SystemError {
            code: Code::ReadOnly,
            stage: Stage::Validate,
            partial_effect,
            ..
        })) if partial_effect == services::PartialEffect::default()
    ));
}
