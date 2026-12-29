use super::{
    rejection::{Case, file_sync as scenario},
    rejection_host::run,
    *,
};
#[test]
fn scenario_trace() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("keep.json", scenario::KEEP)]);
    let mut backend = FatBackend::new(&mut disk, layout);
    backend.inject(Stage::FileSync);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let v = run(Case::FileSync, &mut files);
    let first = v.results[0].reply.operation_id.unwrap();
    assert_eq!(files.volume_failure(), Some(first));
    assert!(
        matches!(&v.results[0].reply.result,Err(shell::Error::Service(e)) if e.stage==Stage::FileSync && e.partial_effect.written_bytes>0 && !e.partial_effect.persistence_confirmed)
    );
    assert!(
        matches!(&v.results[3].reply.result,Err(shell::Error::Service(e)) if e.code==Code::Offline)
    );
    assert!(
        matches!(&v.results[6].reply.result,Ok(shell::Output::Explanation{record,..}) if record.id==first)
    );
}
