use embedded_graphics::{prelude::*, primitives::Rectangle};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct FileScrollbar {
    pub track: Rectangle,
    pub max_scroll: usize,
    thumb_height: u32,
}

impl FileScrollbar {
    pub fn new(body: Rectangle, row: u32, entries: usize) -> Option<Self> {
        let rows = body.size.height / row;
        // 文件状态栏与列表矩形的下缘共用四个像素。
        let height = (rows * row).min(body.size.height.saturating_sub(4));
        if rows == 0 || entries <= rows as usize {
            return None;
        }
        let width = row / 2;
        let track = Rectangle::new(
            body.top_left + Point::new((body.size.width - width) as i32, 0),
            Size::new(width, height),
        );
        Some(Self {
            track,
            max_scroll: entries - rows as usize,
            thumb_height: (height * rows / entries as u32).max(width),
        })
    }

    fn travel(self) -> usize {
        (self.track.size.height - self.thumb_height) as usize
    }

    pub fn thumb(self, scroll: usize) -> Rectangle {
        let offset =
            (scroll.min(self.max_scroll) * self.travel() + self.max_scroll / 2) / self.max_scroll;
        Rectangle::new(
            self.track.top_left + Point::new(0, offset as i32),
            Size::new(self.track.size.width, self.thumb_height),
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct FileDrag {
    pub bar: FileScrollbar,
    pub start_y: i32,
    pub start_scroll: usize,
}

impl FileDrag {
    pub fn scroll_at(self, y: i32) -> usize {
        if y == self.start_y {
            return self.start_scroll;
        }
        let top = self.bar.thumb(self.start_scroll).top_left.y - self.bar.track.top_left.y;
        let travel = self.bar.travel();
        let offset = (top + y - self.start_y).clamp(0, travel as i32) as usize;
        (offset * self.bar.max_scroll + travel / 2) / travel
    }
}
