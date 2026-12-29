//! 工作台故障验收在真实 View 上使用内存 FAT，宿主输出与来宾串口分开标记。
extern crate std;
mod scenario;
use super::*;
use scenario::{STEPS, Step};

fn emit(kind: &str, reply: &shell::Reply) {
    let mut text = String::new();
    shell::render::reply(&mut text, reply).unwrap();
    std::println!("FS:{kind} {text}");
}

fn drain(v: &mut View, files: &mut FileService<impl Backend>) {
    for _ in 0..16 {
        if !v.pending() {
            return;
        }
        let mut pixels = vec![0; v.geometry().pixels()];
        v.render(&mut Surface::new(v.geometry(), &mut pixels).unwrap());
        let old = v.details.as_ref().map(|r| r.command_id);
        v.execute_pending_with_reply(files, |reply| emit("REPLY", reply));
        if let Some(detail) = &v.details
            && old != Some(detail.command_id)
        {
            emit("DETAIL", detail);
        }
    }
    panic!("FileSync scenario did not settle");
}

fn observe(v: &mut View, name: &str, focus: &str, results: usize) {
    assert_eq!(format!("{:?}", v.focus), focus, "{name}");
    assert_eq!(v.results.len(), results, "{name}");
    assert_eq!(v.details.is_some(), focus == "CloseDetails", "{name}");
    assert_eq!(v.page.is_ok(), results == 0, "{name}");
    assert_eq!(v.resets, 0);
    std::println!(
        "FS:FRAME name={name} focus={focus} results={results} details={} entries={} list_ok={} list_generation={} update={} change={} pending={} left={} power={} button_releases={} evicted={} resets={}",
        u8::from(v.details.is_some()),
        v.page.as_ref().map_or(0, |p| p.entries.len()),
        u8::from(v.page.is_ok()),
        v.list_generation,
        v.update.label(),
        v.change_operation.map_or(0, |op| op.sequence),
        u8::from(v.pending()),
        u8::from(v.left),
        v.power.label(),
        v.button_releases,
        v.evicted,
        v.resets
    );
    let probes = scenario::probes(name);
    if probes.is_empty() {
        return;
    }
    let mut pixels = vec![0; v.geometry().pixels()];
    v.render(&mut Surface::new(v.geometry(), &mut pixels).unwrap());
    let mut masks = String::new();
    for &(x, y, text) in probes {
        let color = if matches!(name, "fs-failed" | "fs-offline") {
            0xa12c2a
        } else {
            0x202f2a
        };
        for col in 0..scenario::columns(text) {
            let left = x + 10 * col;
            let mut hash = 0xcbf29ce484222325u64;
            for row in y..y + 20 {
                for px in left..left + 10 {
                    hash = (hash ^ u64::from(pixels[row * 1024 + px] == color))
                        .wrapping_mul(0x100000001b3);
                }
            }
            write!(masks, " {hash:016x}").unwrap();
        }
    }
    std::println!("FS:INK {name}{masks}");
}

#[test]
fn scenario_trace() {
    let (mut disk, layout) = formatted();
    seed_files(&mut disk, &layout, &[("keep.json", scenario::KEEP)]);
    let mut backend = FatBackend::new(&mut disk, layout);
    backend.inject(Stage::FileSync);
    let mut files = FileService::new(backend, BootId([1; 16])).unwrap();
    let first = files
        .execute(
            &Path::root(),
            Request::List {
                path: "/data",
                cursor: None,
            },
        )
        .unwrap();
    assert!(matches!(first.result,Ok(Output::List(page)) if page.entries.len()==1));
    std::println!("\nFS:BOOT {:032x}", u128::from_be_bytes(files.boot_id().0));
    let mut v = view();
    drain(&mut v, &mut files);
    observe(&mut v, "workbench-initial", "Input", 0);
    for &step in STEPS {
        match step {
            Step::Click(x, y) => {
                let d = Point::new(x.into(), y.into()) - v.pointer;
                v.event(Event::PointerMove {
                    dx: d.x as i16,
                    dy: d.y as i16,
                });
                v.event(Event::PointerButton { down: true });
                v.event(Event::PointerButton { down: false });
            }
            Step::Park => v.event(Event::PointerMove {
                dx: 750 - v.pointer.x as i16,
                dy: 68 - v.pointer.y as i16,
            }),
            Step::Enter => key(&mut v, KeyCode::Return),
            Step::Escape => key(&mut v, KeyCode::Escape),
            Step::Type(text) => {
                for ch in text.chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::ExplainFirst => {
                let id = v.results[0].reply.operation_id.unwrap();
                for ch in format!("explain {id}").chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::Check(name, focus, count) => observe(&mut v, name, focus, count),
        }
        drain(&mut v, &mut files);
    }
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
