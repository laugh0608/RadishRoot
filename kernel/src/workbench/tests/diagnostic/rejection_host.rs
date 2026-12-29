//! 工作台故障验收在真实 View 上使用内存 FAT，宿主输出与来宾串口分开标记。
extern crate std;

use super::rejection::{self, Case, Step};
use super::*;

pub(super) fn emit(case: Case, kind: &str, reply: &shell::Reply) {
    let mut text = String::new();
    shell::render::reply(&mut text, reply).unwrap();
    std::println!("{}{kind} {text}", case.prefix());
}

fn drain(case: Case, v: &mut View, files: &mut FileService<impl Backend>) {
    for _ in 0..16 {
        if !v.pending() {
            return;
        }
        let mut pixels = vec![0; v.geometry().pixels()];
        v.render(&mut Surface::new(v.geometry(), &mut pixels).unwrap());
        let old = v.details.as_ref().map(|r| r.command_id);
        v.execute_pending_with_reply(files, |reply| emit(case, "REPLY", reply));
        if let Some(detail) = &v.details
            && old != Some(detail.command_id)
        {
            emit(case, "DETAIL", detail);
        }
    }
    panic!("rejection scenario did not settle");
}

fn observe(case: Case, v: &mut View, name: &str, focus: &str, results: usize) {
    assert_eq!(format!("{:?}", v.focus), focus, "{name}");
    let evicted = if case == Case::Capacity {
        results.saturating_sub(16)
    } else {
        0
    };
    assert_eq!(v.results.len(), results - evicted, "{name}");
    assert_eq!(v.evicted, evicted as u64, "{name}");
    assert_eq!(v.details.is_some(), focus == "CloseDetails", "{name}");
    assert_eq!(
        v.page.is_ok(),
        matches!(case, Case::ReadOnly | Case::Capacity) || (case == Case::FileSync && results == 0),
        "{name}"
    );
    assert_eq!(v.resets, 0);
    std::println!(
        "{}FRAME name={name} notice={:?} focus={focus} results={} details={} entries={} list_ok={} list_generation={} update={} change={} pending={} left={} power={} button_releases={} evicted={} resets={}",
        case.prefix(),
        v.notice,
        v.results.len(),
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
    let probes = case.probes(name);
    if probes.is_empty() {
        return;
    }
    let mut pixels = vec![0; v.geometry().pixels()];
    v.render(&mut Surface::new(v.geometry(), &mut pixels).unwrap());
    let mut masks = String::new();
    for &(x, y, text) in probes {
        let [r, g, b] = rejection::ink(name, y);
        let color = u32::from_be_bytes([0, r, g, b]);
        for col in 0..rejection::columns(text) {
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
    std::println!("{}INK {name}{masks}", case.prefix());
}

pub(super) fn run(case: Case, files: &mut FileService<impl Backend>) -> View {
    let first = files
        .execute(
            &Path::root(),
            Request::List {
                path: "/data",
                cursor: None,
            },
        )
        .unwrap();
    if matches!(case, Case::NoVolume | Case::MountFailure) {
        let error = first.result.unwrap_err();
        assert_eq!((error.code, error.stage), (Code::Corrupt, Stage::Mount));
        assert_eq!(files.volume_failure(), Some(first.operation_id));
        assert_eq!(files.volume().is_none(), case == Case::NoVolume);
    } else {
        assert!(matches!(first.result,Ok(Output::List(page)) if page.entries.len()==1));
    }
    std::println!(
        "\n{}BOOT {:032x}",
        case.prefix(),
        u128::from_be_bytes(files.boot_id().0)
    );
    let mut v = view();
    drain(case, &mut v, files);
    observe(case, &mut v, "workbench-initial", "Input", 0);
    if case == Case::Capacity {
        capacity::preload(files);
    }
    let mut draft = "";
    for &step in case.steps() {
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
            Step::Enter | Step::EnterLarge => key(&mut v, KeyCode::Return),
            Step::Escape => key(&mut v, KeyCode::Escape),
            Step::OperationId(sequence) => {
                let id = OperationId {
                    boot: files.boot_id(),
                    sequence,
                };
                for ch in format!("{id}").chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::FillResults => {
                for _ in rejection::capacity::PAD {
                    for ch in "pwd".chars() {
                        v.event(Event::Text(ch));
                    }
                    key(&mut v, KeyCode::Return);
                    drain(case, &mut v, files);
                }
            }
            Step::Type(text) => {
                draft = text;
                for ch in text.chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::ExplainFirst | Step::ExplainStartup => {
                let id = if matches!(step, Step::ExplainStartup) {
                    files.volume_failure().unwrap()
                } else {
                    v.results[0].reply.operation_id.unwrap()
                };
                for ch in format!("explain {id}").chars() {
                    v.event(Event::Text(ch));
                }
            }
            Step::Check(name, focus, count) => {
                if case == Case::Capacity {
                    capacity::checkpoint(&v, files, count);
                }
                if case == Case::ReadOnly && count == 0 {
                    assert_eq!(files.next_operation_id().unwrap().sequence, 3, "{name}");
                    assert!(v.shell.history().is_empty(), "{name}");
                    assert!(!v.pending(), "{name}");
                    assert_eq!(
                        v.notice == Notice::InputInvalid,
                        name.starts_with("ro-invalid-"),
                        "{name}"
                    );
                    if focus == "DialogInput" {
                        assert_eq!(v.path_editor.text(), draft, "{name}");
                        assert!(matches!(v.dialog, Some(FileDialog::DiagnosticExport)));
                    } else {
                        assert!(v.dialog.is_none() && v.path_editor.text().is_empty());
                    }
                    draft = "";
                }
                observe(case, &mut v, name, focus, count);
            }
        }
        drain(case, &mut v, files);
    }
    if matches!(case, Case::ReadOnly | Case::Capacity) {
        assert_eq!(
            files.next_operation_id().unwrap().sequence,
            if case == Case::Capacity {
                rejection::capacity::NEXT
            } else {
                4
            }
        );
        for ch in "shutdown".chars() {
            v.event(Event::Text(ch));
        }
        key(&mut v, KeyCode::Return);
        drain(case, &mut v, files);
    }
    v
}
