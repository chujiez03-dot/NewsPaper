//! 两倍宽的跨页拆成左右两页。

use crate::pdf::RawPage;
use duibao_contracts::common::Rect;
use duibao_contracts::page::SpreadHalf;

pub(crate) fn is_spread(page_width: f32, normal_width: f32) -> bool {
    page_width > normal_width * 1.8
}

/// 按字符中心归到左右页；图片跨中线时两边各裁一份。坐标改为相对半页。
pub(crate) fn split(page: RawPage) -> [(SpreadHalf, RawPage); 2] {
    let half = page.width / 2.0;
    [(SpreadHalf::Left, 0.0), (SpreadHalf::Right, half)].map(|(side, offset)| {
        let mut keep = false;
        let glyphs = page
            .glyphs
            .iter()
            .filter(|g| {
                // 空格没有位置，跟随前一个字符
                if g.ch != ' ' {
                    let center = g.rect.x + g.rect.width / 2.0;
                    keep = (center >= half) == (side == SpreadHalf::Right);
                }
                keep
            })
            .map(|g| {
                let mut g = g.clone();
                if g.ch != ' ' {
                    g.rect.x -= offset;
                }
                g
            })
            .collect();
        let images = page
            .images
            .iter()
            .filter_map(|r| {
                let x = (r.x - offset).max(0.0);
                let width = (r.x + r.width - offset).min(half) - x;
                (width >= 8.0).then_some(Rect { x, width, ..*r })
            })
            .collect();
        let part = RawPage {
            width: half,
            height: page.height,
            glyphs,
            images,
        };
        (side, part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::Glyph;

    #[test]
    fn splits_text_and_crossing_image() {
        let glyph = |x| Glyph {
            ch: 'a',
            rect: Rect {
                x,
                y: 0.0,
                width: 4.0,
                height: 8.0,
            },
            ..Glyph::space()
        };
        let page = RawPage {
            width: 1500.0,
            height: 1500.0,
            glyphs: vec![glyph(100.0), Glyph::space(), glyph(800.0)],
            images: vec![Rect {
                x: 700.0,
                y: 10.0,
                width: 100.0,
                height: 50.0,
            }],
        };
        let [(_, left), (_, right)] = split(page);
        assert_eq!(left.glyphs.len(), 2);
        assert_eq!((right.glyphs.len(), right.glyphs[0].rect.x), (1, 50.0));
        assert_eq!((left.images[0].x, left.images[0].width), (700.0, 50.0));
        assert_eq!((right.images[0].x, right.images[0].width), (0.0, 50.0));
        assert!(is_spread(1544.2, 753.0) && !is_spread(753.0, 753.0));
    }
}
