//! 页面坐标上的小工具（pt，原点左上）。

use duibao_contracts::common::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bx {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bx {
    pub fn from_rect(r: &Rect) -> Self {
        Bx {
            x0: r.x,
            y0: r.y,
            x1: r.x + r.width,
            y1: r.y + r.height,
        }
    }

    pub fn rect(&self) -> Rect {
        Rect {
            x: self.x0,
            y: self.y0,
            width: self.x1 - self.x0,
            height: self.y1 - self.y0,
        }
    }

    pub fn union(&self, o: &Bx) -> Bx {
        Bx {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }

    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }

    pub fn cx(&self) -> f32 {
        (self.x0 + self.x1) / 2.0
    }

    pub fn cy(&self) -> f32 {
        (self.y0 + self.y1) / 2.0
    }

    pub fn area(&self) -> f32 {
        self.w().max(0.0) * self.h().max(0.0)
    }

    /// 水平重叠长度（可为负：两者之间的间隙）。
    pub fn x_overlap(&self, o: &Bx) -> f32 {
        self.x1.min(o.x1) - self.x0.max(o.x0)
    }

    pub fn y_overlap(&self, o: &Bx) -> f32 {
        self.y1.min(o.y1) - self.y0.max(o.y0)
    }

    /// 水平重叠占较窄者的比例。
    pub fn x_overlap_ratio(&self, o: &Bx) -> f32 {
        self.x_overlap(o) / self.w().min(o.w()).max(1.0)
    }
}
