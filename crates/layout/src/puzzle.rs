//! 填字游戏模块：版面上有单独成行的 "Across" 和 "Down" 小标题时，
//! 把从模块标题到版底、含题号列表的整块切出来，不参与分栏和成文。

use crate::geom::Bx;
use crate::lines::{Line, PageLines};

/// 模块标题在 "Across" 之上多远以内（pt）。
const HEADER_REACH: f32 = 450.0;
/// 找不到 "Previous Puzzle’s Solution" 时的模块宽度。
const MODULE_WIDTH: f32 = 360.0;

fn is_word(l: &Line, word: &str) -> bool {
    l.text.trim() == word
}

fn bold(l: &Line) -> bool {
    l.font.contains("Bold") && !l.font.contains("Semibold")
}

/// 填字模块的外框；版面上没有这对小标题就是 `None`。
pub(crate) fn module_box(lines: &[Line], page_height: f32, page_width: f32) -> Option<Bx> {
    let across = lines.iter().find(|l| is_word(l, "Across"))?;
    let down = lines.iter().find(|l| is_word(l, "Down"))?;
    let left = across.bx.x0.min(down.bx.x0);
    let right = lines
        .iter()
        .find(|l| l.text.trim().starts_with("Previous Puzzle") && l.bx.y0 > across.bx.y0)
        .map_or(left + MODULE_WIDTH, |l| l.bx.x1 + 30.0)
        .min(page_width);
    // 模块标题：同一左沿、在 "Across" 之上的最高一行粗体大字
    let top = lines
        .iter()
        .filter(|l| {
            bold(l)
                && l.size >= 11.0
                && (l.bx.x0 - left).abs() < 6.0
                && l.bx.y1 <= across.bx.y0
                && l.bx.y0 >= across.bx.y0 - HEADER_REACH
        })
        .map(|l| l.bx.y0)
        .fold(f32::MAX, f32::min);
    let top = if top == f32::MAX {
        across.bx.y0 - 40.0
    } else {
        top
    };
    Some(Bx {
        x0: left - 6.0,
        y0: top - 2.0,
        x1: right,
        y1: page_height,
    })
}

/// 把模块里的文字行去掉。返回外框，调用方用它去掉模块里的图。
pub(crate) fn cut(pl: &mut PageLines, page_height: f32, page_width: f32) -> Option<Bx> {
    let bx = module_box(&pl.lines, page_height, page_width)?;
    let inside = |b: &Bx| (bx.x0..=bx.x1).contains(&b.cx()) && b.cy() >= bx.y0;
    pl.lines.retain(|l| !inside(&l.bx));
    pl.vertical.retain(|l| !inside(&l.bx));
    Some(bx)
}
