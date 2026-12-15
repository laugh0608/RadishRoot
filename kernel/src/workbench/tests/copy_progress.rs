use super::*;

#[test]
fn narrow_copy_bar_uses_accepted_bytes_and_preserves_diagnostics() {
    let mut v = View::new(Geometry::new(320, 240).unwrap());
    let mut pixels = vec![0; v.geometry.pixels()];
    let mut record = OperationRecord {
        id: OperationId {
            boot: BootId([1; 16]),
            sequence: 5,
        },
        request_kind: RequestKind::Copy,
        target: None,
        source: None,
        total_bytes: None,
        stage: Stage::Copy,
        last_completed: None,
        status: Status::Running,
        partial_effect: PartialEffect::default(),
        error: None,
    };
    // 320 像素宽的窗口保留左右各 12 像素。中间取整、全量待写回和空文件分别覆盖。
    for (total, accepted, status, notice, foreground, width, track) in [
        (None, 0, Status::Running, Notice::Ready, 0, 0, false),
        (Some(0), 0, Status::Running, Notice::Ready, 0, 0, true),
        (
            Some(3),
            1,
            Status::Running,
            Notice::Ready,
            0x40735d,
            98,
            true,
        ),
        (
            Some(usize::MAX as u64),
            usize::MAX / 2,
            Status::Running,
            Notice::Ready,
            0x40735d,
            147,
            true,
        ),
        (
            Some(3),
            3,
            Status::Flushing,
            Notice::Ready,
            0x40735d,
            296,
            true,
        ),
        (
            Some(3),
            3,
            Status::Failed,
            Notice::Ready,
            0xa12c2a,
            296,
            true,
        ),
        (
            Some(3),
            1,
            Status::Failed,
            Notice::Ready,
            0xa12c2a,
            98,
            true,
        ),
        (
            Some(0),
            0,
            Status::Succeeded,
            Notice::Ready,
            0x266f42,
            296,
            true,
        ),
        (Some(3), 1, Status::Running, Notice::InputFull, 0, 0, false),
    ] {
        record.status = status;
        record.total_bytes = total;
        record.partial_effect.written_bytes = accepted;
        record.stage = match status {
            Status::Flushing | Status::Failed => Stage::FileSync,
            Status::Succeeded => Stage::Complete,
            _ => Stage::Copy,
        };
        v.notice = notice;
        if matches!(status, Status::Failed | Status::Succeeded) {
            v.copy_progress = None;
            v.details = Some(shell::Reply {
                command_id: 1,
                operation_id: Some(record.id),
                result: Ok(shell::Output::Explanation {
                    record: record.clone(),
                    events: vec![],
                    events_evicted: 0,
                }),
            });
        } else {
            v.details = None;
            v.copy_progress = record.copy_progress();
        }
        v.render(&mut Surface::new(v.geometry, &mut pixels).unwrap());
        let scanline = &pixels[37 * 320..38 * 320];
        assert_eq!(scanline[11], 0xeff2ef);
        assert!(scanline[12..12 + width].iter().all(|&px| px == foreground));
        let background = if track { 0xb0beb5 } else { 0xeff2ef };
        assert!(scanline[12 + width..308].iter().all(|&px| px == background));
        assert_eq!(scanline[308], 0xeff2ef);
    }
}
