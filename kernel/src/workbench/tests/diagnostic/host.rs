//! 在内存 FAT 上用真实 View 处理验收输入。只输出宿主事实，不伪造 guest 事件。
extern crate std;
use super::{
    scenario::{STEPS, Step},
    *,
};

fn execute(view: &mut View, files: &mut FileService<impl Backend>) {
    for _ in 0..16 {
        if !view.pending() {
            return;
        }
        let mut pixels = vec![0; view.geometry().pixels()];
        view.render(&mut Surface::new(view.geometry(), &mut pixels).unwrap());
        view.execute_pending_with_reply(files, |reply| {
            let mut line = String::new();
            shell::render::reply(&mut line, reply).unwrap();
            std::println!("A2:REPLY {line}");
        });
    }
    panic!("A2 host refresh did not settle");
}

fn checkpoint(view: &mut View, name: &str, focus: &str, results: usize, generation: u64) {
    assert_eq!(format!("{:?}", view.focus), focus, "{name}");
    assert_eq!(view.results.len(), results, "{name}");
    assert_eq!(view.list_generation, generation, "{name}");
    assert_eq!(
        view.page.as_ref().unwrap().entries.len(),
        if generation == 0 { 2 } else { 3 }
    );
    assert_eq!(view.resets, 0);
    if name == "a2-invalid" {
        assert_eq!(view.notice, Notice::InputInvalid);
    }
    let target = match name {
        "a2-target" => "/data/new report.json",
        "a2-cancel" => "/data/keep.json",
        "a2-conflict" | "a2-confirm" => "/data/replace.json",
        _ => return,
    };
    let mut pixels = vec![0; view.geometry().pixels()];
    view.render(&mut Surface::new(view.geometry(), &mut pixels).unwrap());
    // 输出标题和预览区的字形掩码，由 xtask 按独立的锁定 BDF 期望核验。
    let mask = |top: usize, text: &str| {
        let mut hash = 0xcbf29ce484222325u64;
        for y in top..top + 20 {
            for x in 280..280 + text.len() * 10 {
                let ink = pixels[y * 1024 + x] == 0x202f2a;
                hash = (hash ^ u64::from(ink)).wrapping_mul(0x100000001b3);
            }
        }
        hash
    };
    let title = if name == "a2-target" {
        "Export diagnostics to"
    } else {
        "Replace diagnostic export?"
    };
    std::println!(
        "A2:MASK {name} {:016x} {:016x}",
        mask(314, title),
        mask(336, target)
    );
}

#[test]
fn scenario_trace() {
    let (mut disk, layout) = formatted();
    seed_files(
        &mut disk,
        &layout,
        &[
            ("keep.json", b"A2-cancel-must-preserve-this"),
            ("replace.json", b"A2-stale-before-overwrite"),
        ],
    );
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    // 与 file_runtime::run 先查询 DATA 根目录的顺序一致。工作台随后自行加载第一页。
    let first = files
        .execute(
            &Path::root(),
            Request::List {
                path: "/data",
                cursor: None,
            },
        )
        .unwrap();
    assert!(matches!(first.result, Ok(Output::List(page)) if page.entries.len() == 2));
    let mut v = view();
    std::println!(
        "\nA2:HOST boot_id={:032x}",
        u128::from_be_bytes(files.boot_id().0)
    );
    execute(&mut v, &mut files);
    for &step in STEPS {
        match step {
            Step::FocusExport => {
                for _ in 0..FOCUS.len() {
                    key(&mut v, KeyCode::Tab);
                    if v.focus == Focus::DiagnosticExport {
                        break;
                    }
                }
                assert_eq!(v.focus, Focus::DiagnosticExport);
            }
            Step::Click(x, y) => {
                let delta = Point::new(x.into(), y.into()) - v.pointer;
                v.event(Event::PointerMove {
                    dx: delta.x as i16,
                    dy: delta.y as i16,
                });
                v.event(Event::PointerButton { down: true });
                v.event(Event::PointerButton { down: false });
            }
            Step::Tab => key(&mut v, KeyCode::Tab),
            Step::Enter => key(&mut v, KeyCode::Return),
            Step::Escape => key(&mut v, KeyCode::Escape),
            Step::Text(text) => {
                for ch in text.chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::Explain(index) => {
                let id = v.results[index].reply.operation_id.unwrap();
                for ch in format!("explain {id}").chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::Check(name, focus, results, generation) => {
                checkpoint(&mut v, name, focus, results, generation);
            }
        }
        execute(&mut v, &mut files);
    }
    for (key, path) in [
        ("CREATED", "new report.json"),
        ("REPLACED", "replace.json"),
        ("KEPT", "keep.json"),
    ] {
        let reply = files
            .execute(
                &Path::root(),
                Request::Read {
                    path,
                    offset: 0,
                    limit: services::MAX_BYTES,
                    reference: None,
                },
            )
            .unwrap();
        let Ok(Output::Read {
            bytes, eof: true, ..
        }) = reply.result
        else {
            panic!("A2 host read {path}")
        };
        let text = String::from_utf8(bytes).unwrap();
        if key == "KEPT" {
            assert_eq!(text, "A2-cancel-must-preserve-this");
        }
        std::println!("A2:{key} {text}");
    }
}
