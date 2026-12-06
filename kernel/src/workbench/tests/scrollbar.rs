use super::*;
use embedded_graphics::{prelude::Size, primitives::Rectangle};

#[test]
fn one_visible_row_keeps_the_grab_position_and_reaches_both_ends() {
    // 320×240 同时显示详情时，列表只有一行。多个目录位置共用一个滑块像素。
    let body = Rectangle::new(Point::new(14, 92), Size::new(292, 14));
    let bar = FileScrollbar::new(body, 14, 200).unwrap();
    let start_scroll = 100;
    let grab = FileDrag {
        bar,
        start_y: bar.thumb(start_scroll).top_left.y + 3,
        start_scroll,
    };
    assert_eq!(grab.scroll_at(grab.start_y), start_scroll);
    assert_eq!(grab.scroll_at(0), 0);
    assert_eq!(grab.scroll_at(239), 199);
    assert!(FileScrollbar::new(body, 14, 1).is_none());
}

fn move_to(view: &mut View, x: i32, y: i32) {
    let delta = Point::new(x, y) - view.pointer;
    view.event(Event::PointerMove {
        dx: delta.x as i16,
        dy: delta.y as i16,
    });
}

#[test]
fn file_drag_reset_refresh_and_short_page_discard_capture() {
    let (mut disk, layout) = formatted();
    let mut files = FileService::new(FatBackend::new(&mut disk, layout), BootId([1; 16])).unwrap();
    for i in 0..80 {
        files
            .execute(
                &Path::root(),
                Request::CreateText {
                    path: &format!("f{i:02}.txt"),
                    text: "x",
                },
            )
            .unwrap()
            .result
            .unwrap();
    }
    let mut v = view();
    v.execute_pending(&mut files);
    v.event(Event::Text('x'));
    move_to(&mut v, 396, 162);
    v.event(Event::PointerButton { down: true });
    move_to(&mut v, 750, 767);
    assert_eq!((v.file_scroll, v.file_row, v.editor.text()), (58, 0, "x"));
    v.event(Event::InputReset);
    move_to(&mut v, 396, 152);
    v.event(Event::PointerButton { down: false });
    assert_eq!((v.file_scroll, v.left, v.editor.text()), (58, false, ""));
    assert!(v.details.is_none() && !v.pending());

    // 轨道的点击翻一个可见窗口；两端都受当前目录页约束。
    v.event(Event::PointerButton { down: true });
    v.event(Event::PointerButton { down: false });
    assert_eq!(v.file_scroll, 36);
    move_to(&mut v, 396, 675);
    v.event(Event::PointerButton { down: true });
    v.event(Event::PointerButton { down: false });
    assert_eq!(v.file_scroll, 58);
    v.event(Event::PointerButton { down: true });
    v.activate(Focus::Refresh);
    v.execute_pending(&mut files);
    move_to(&mut v, 396, 450);
    v.event(Event::PointerButton { down: false });
    assert_eq!((v.file_row, v.file_scroll), (0, 0));
    assert!(v.file_drag.is_none());

    v.page.as_mut().unwrap().entries.truncate(22);
    assert!(Layout::new(&v).file_scrollbar.is_none());
    move_to(&mut v, 396, 675);
    v.event(Event::PointerButton { down: true });
    v.event(Event::PointerButton { down: false });
    assert_eq!(v.file_row, 21);
}
