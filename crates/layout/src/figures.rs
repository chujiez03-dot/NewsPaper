//! 找插图：合并图片碎片、配说明和署名、框出矢量图表，并归到文章。

use crate::columns::PageLayout;
use crate::geom::Bx;
use crate::lines::{Line, PageLines};
use crate::roles::{Profile, bound};
use crate::text::Dict;
use duibao_contracts::article::FigureKind;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub(crate) struct Fig {
    pub kind: FigureKind,
    pub bx: Bx,
    pub caption: Option<String>,
    pub credit: Option<String>,
}

/// 把贴在一起的图片（切片）并成一块。
pub(crate) fn merge(mut boxes: Vec<Bx>) -> Vec<Bx> {
    let mut i = 0;
    while i < boxes.len() {
        let mut j = i + 1;
        while j < boxes.len() {
            let (a, b) = (boxes[i], boxes[j]);
            if a.x_overlap(&b) > -2.0 && a.y_overlap(&b) > -2.0 {
                boxes[i] = a.union(&b);
                boxes.swap_remove(j);
                j = i + 1;
            } else {
                j += 1;
            }
        }
        i += 1;
    }
    boxes.retain(|b| b.w() >= 60.0 && b.h() >= 60.0);
    boxes
}

/// `editorial`：在多个版面出现过的字体族，广告字体不在其中。
pub(crate) fn find(
    layout: &PageLayout,
    pl: &PageLines,
    images: &[Bx],
    editorial: &HashSet<String>,
    profile: &Profile,
    dict: &Dict,
) -> Vec<(usize, Fig)> {
    let mut out: Vec<(usize, Fig)> = Vec::new();
    let caption_like = |l: &Line| {
        (7.2..10.5).contains(&l.size)
            && editorial.contains(l.family())
            && !profile.families.contains(l.family())
    };
    for &img in images {
        let caption = caption(&pl.lines, img, &caption_like, dict);
        let credit = pl
            .vertical
            .iter()
            .find(|v| {
                let side = (v.bx.x0 - img.x1).abs().min((v.bx.x1 - img.x0).abs());
                side < 14.0 && v.bx.y_overlap(&img) > 0.0
            })
            .map(|v| v.text.clone());
        // 有说明或署名的才是新闻图片；广告和装饰图两样都没有
        if caption.is_none() && credit.is_none() {
            continue;
        }
        if let Some(part) = owner(layout, img) {
            let figure = Fig {
                kind: FigureKind::Photo,
                bx: img,
                caption,
                credit,
            };
            out.push((part, figure));
        }
    }

    for source in &pl.lines {
        if !(source.text.starts_with("Source") && source.size < 7.8)
            || !editorial.contains(source.family())
        {
            continue;
        }
        let Some(bx) = chart_box(&pl.lines, source, profile) else {
            continue;
        };
        if out
            .iter()
            .any(|(_, f)| f.bx.y_overlap(&bx) > 0.0 && f.bx.x_overlap(&bx) > 0.0)
        {
            continue;
        }
        if let Some(part) = owner(layout, bx) {
            let figure = Fig {
                kind: FigureKind::Chart,
                bx,
                caption: None,
                credit: Some(source.text.clone()),
            };
            out.push((part, figure));
        }
    }
    out
}

fn caption(lines: &[Line], img: Bx, like: &impl Fn(&Line) -> bool, dict: &Dict) -> Option<String> {
    let near = |b: &Bx| {
        let below = (-3.0..24.0).contains(&(b.y0 - img.y1)) && b.x_overlap(&img) > 10.0;
        let above = (-3.0..14.0).contains(&(img.y0 - b.y1)) && b.x_overlap(&img) > 10.0;
        let inside =
            b.x0 >= img.x0 - 3.0 && b.x1 <= img.x1 + 3.0 && b.y0 >= img.y0 && b.y1 <= img.y1;
        let beside =
            (-3.0..16.0).contains(&(b.x0 - img.x1).max(img.x0 - b.x1)) && b.y_overlap(&img) > 0.0;
        below || inside || above || beside
    };
    let first = lines.iter().find(|l| like(l) && near(&l.bx))?;
    let mut group = vec![first];
    for l in lines {
        let last = bound(group.iter().copied())?;
        if like(l)
            && (-2.0..5.0).contains(&(l.bx.y0 - group.last().unwrap().bx.y1))
            && l.bx.x_overlap(&last) > 0.0
        {
            group.push(l);
        }
    }
    let mut text = String::new();
    group.iter().for_each(|l| dict.append(&mut text, &l.text));
    Some(text)
}

/// 从 "Source:" 一行向上，把连着的图表文字圈起来。
fn chart_box(lines: &[Line], source: &Line, profile: &Profile) -> Option<Bx> {
    let mut bx = source.bx;
    let mut count = 0;
    for l in lines.iter().rev() {
        if l.bx.y1 > bx.y1 + 1.0 || profile.families.contains(l.family()) || l.size > 19.0 {
            continue;
        }
        if bx.y0 - l.bx.y1 < 28.0 && l.bx.x_overlap(&bx) > -12.0 && l.bx.w() < 260.0 {
            bx = bx.union(&l.bx);
            count += 1;
        }
    }
    (count >= 5 && bx.h() >= 60.0 && bx.w() >= 80.0).then_some(bx)
}

fn owner(layout: &PageLayout, b: Bx) -> Option<usize> {
    let cover = layout
        .modules
        .iter()
        .filter(|m| m.head.y0 <= b.cy() && b.cx() >= m.span.0 - 4.0 && b.cx() <= m.span.1 + 4.0)
        .max_by(|a, c| a.head.y0.total_cmp(&c.head.y0));
    // 图在标题上方的版式
    let below = layout
        .modules
        .iter()
        .filter(|m| (-10.0..70.0).contains(&(m.head.y0 - b.y1)) && m.head.x_overlap(&b) > 0.0)
        .min_by(|a, c| a.head.y0.total_cmp(&c.head.y0));
    let covered_text = cover.is_some_and(|m| {
        layout.parts[m.part]
            .chunks
            .iter()
            .any(|c| c.bx.y1 > b.y0 + 10.0 && c.bx.x_overlap(&b) > -12.0)
    });
    match (cover, below) {
        (Some(c), _) if covered_text => Some(c.part),
        (_, Some(d)) => Some(d.part),
        (c, None) => c.map(|m| m.part),
    }
}
