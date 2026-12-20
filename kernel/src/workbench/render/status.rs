use super::*;

pub(super) fn draw(s: &mut Surface<'_>, view: &View, l: &Layout) {
    let width = view.geometry.width() - 24;
    let caption = rect(12, l.row * 2 + 12, width, l.row);
    if let Some(e) = &view.power_error {
        let text = format!(
            "Power FAILED {:?} at {:?}; writes blocked. Open original operation details.",
            e.code, e.stage
        );
        label(s, caption, &text, style::ERROR, l.cw);
        return;
    }
    let ordinary = matches!(view.notice, Notice::Ready | Notice::Executing);
    if ordinary
        && let Some(copy) = view.copy_progress.or_else(|| {
            let Ok(shell::Output::Explanation { record, .. }) = &view.details.as_ref()?.result
            else {
                return None;
            };
            record
                .copy_progress()
                .filter(|p| matches!(p.status, Status::Succeeded | Status::Failed))
        })
    {
        let (prefix, ink) = match copy.status {
            Status::Failed => ("FAILED at ", style::ERROR),
            Status::Succeeded => ("", style::SUCCESS),
            _ => ("", style::ACCENT),
        };
        let mut text = format!(
            "Copy #{}  {prefix}{:?}   {}",
            copy.id.sequence, copy.stage, copy.written_bytes
        );
        if let Some(total) = copy.total_bytes {
            let _ = write!(text, " / {total}");
            // 放在卷状态与文字之间的留白内，复制期间控件的命中区域保持稳定。
            let track = rect(12, l.row * 2 + 8, width, 3);
            let filled = if total == 0 {
                if copy.status == Status::Succeeded {
                    width
                } else {
                    0
                }
            } else {
                (u128::from(width) * (copy.written_bytes as u128).min(u128::from(total))
                    / u128::from(total)) as u32
            };
            fill(s, track, style::BORDER);
            fill(
                s,
                Rectangle::new(track.top_left, Size::new(filled, track.size.height)),
                ink,
            );
        }
        text.push_str(" bytes");
        label(
            s,
            caption,
            &text,
            if copy.status == Status::Failed {
                style::ERROR
            } else {
                style::MUTED
            },
            l.cw,
        );
        return;
    }
    let text = match view.notice {
        Notice::Ready => "Ready. Click / Tab: focus; Enter: activate; Esc: cancel.",
        Notice::Executing => "Executing bounded service request...",
        Notice::InputReset => "Input lost: draft cancelled. Release keys before continuing.",
        Notice::InputFull => "Input rejected: line limit. Enter / Esc clears this line.",
        Notice::InputInvalid => "Input rejected: a diagnostic target path is required.",
        Notice::InputUnavailable => "Input unavailable. See serial diagnostics.",
        Notice::IdentityExhausted => "FAILED: identity exhausted. No further command executed.",
    };
    label(
        s,
        caption,
        text,
        if ordinary { style::MUTED } else { style::ERROR },
        l.cw,
    );
}
