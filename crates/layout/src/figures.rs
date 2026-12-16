//! 找插图：合并图片碎片、配说明和署名、框出矢量图表，并归到文章。

use crate::columns::PageLayout;
use crate::geom::Bx;
use crate::lines::{Line, PageLines};
use crate::roles::{Profile, bound, stacks};
use crate::text::Dict;
use duibao_contracts::article::FigureKind;
use std::cmp::Reverse;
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
            // 仅边缘相接时要对齐，避免把下方错开的广告也并入照片。
            let dx = a.x_overlap(&b);
            let dy = a.y_overlap(&b);
            let aligned_x = (a.x0 - b.x0).abs() < 2.0 && (a.x1 - b.x1).abs() < 2.0;
            let aligned_y = (a.y0 - b.y0).abs() < 2.0 && (a.y1 - b.y1).abs() < 2.0;
            if (dx > 2.0 && dy > 2.0) || (aligned_x && dy > -2.0) || (aligned_y && dx > -2.0) {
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
    // 先按原版的行组成完整说明，再匹配图片。逐图找第一行会把相邻说明的末行截走。
    let pick: Vec<_> = layout
        .caption_lines
        .iter()
        .copied()
        .filter(|&i| editorial.contains(pl.lines[i].family()))
        .collect();
    let captions: Vec<_> = stacks(&pl.lines, &pick, false)
        .into_iter()
        .filter(|group| {
            group
                .iter()
                .any(|&i| pl.lines[i].text.chars().any(char::is_lowercase))
        })
        .map(|group| {
            let bx = bound(group.iter().map(|&i| &pl.lines[i])).unwrap();
            (bx, group)
        })
        .collect();
    let mut best = vec![None; captions.len()];
    let mut credited = vec![false; pl.vertical.len()];
    let mut unassigned = Vec::new();
    for &img in images {
        let caption = captions
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(i, (b, group))| caption_rank(img, *b, group.len()).map(|rank| (i, rank)))
            .max_by_key(|&(_, rank)| rank);
        let credit = pl.vertical.iter().position(|v| {
            let side = (v.bx.x0 - img.x1).abs().min((v.bx.x1 - img.x0).abs());
            side < 14.0 && v.bx.x_overlap(&img) < 3.0 && v.bx.y_overlap(&img) > 2.0
        });
        // 暂无说明或署名的，稍后核对是否为上下排列的组照。
        if caption.is_none() && credit.is_none() {
            unassigned.push(img);
            continue;
        }
        // 跨多图的说明标出整排的宽度，组照按同一个模块归属。
        let mut row = img;
        if let Some((i, _)) = caption {
            let b = captions[i].0;
            if b.x_overlap(&img) > 0.0 && b.w() > img.w() {
                row.x0 = row.x0.min(b.x0);
                row.x1 = row.x1.max(b.x1);
            }
        }
        let Some(part) = owner(layout, row) else {
            unassigned.push(img);
            continue;
        };
        // 正文结束后又有独立的标题（例如视频预告），其下的图片和署名都不属于上文。
        let end = layout.parts[part]
            .chunks
            .iter()
            .map(|c| c.bx.y1)
            .fold(0.0, f32::max);
        let span = layout.modules[part].span;
        if end < img.y0
            && pl.lines.iter().any(|l| {
                l.bx.y0 >= end
                    && l.bx.y1 <= img.y0
                    && l.size >= profile.body_size + 1.35
                    && l.bx.cx() >= span.0
                    && l.bx.cx() <= span.1
            })
        {
            continue;
        }
        // 组照可以共用说明。按来源行去重，优先给位置最合适的图，同等时给大图。
        if let Some((i, rank)) = caption {
            let candidate = (rank, img.area() as usize, Reverse(out.len()));
            best[i] = best[i].max(Some(candidate));
        }
        // 同一条竖排署名可能跨两排；不同位置印了同一个名字仍各自保留。
        let credit = credit.filter(|&i| !credited[i]).map(|i| {
            credited[i] = true;
            pl.vertical[i].text.clone()
        });
        out.push((
            part,
            Fig {
                kind: FigureKind::Photo,
                bx: img,
                caption: None,
                credit,
            },
        ));
    }
    for ((_, group), winner) in captions.into_iter().zip(best) {
        let Some((_, _, Reverse(n))) = winner else {
            continue;
        };
        let mut text = String::new();
        for i in group {
            dict.append(&mut text, &pl.lines[i].text);
        }
        out[n].1.caption = Some(text);
    }

    // 组照的说明可以只在最后一排。只向上补一排紧贴、横向对齐且中间没有文字的照片。
    let direct = out.len();
    for img in unassigned {
        let mut below = out[..direct].iter().filter(|(_, f)| {
            (0.0..14.0).contains(&(f.bx.y0 - img.y1))
                && img.x_overlap_ratio(&f.bx) > 0.8
                && !pl.lines.iter().any(|l| {
                    l.bx.cy() > img.y1 && l.bx.cy() < f.bx.y0 && l.bx.x_overlap(&img) > 0.0
                })
        });
        if let Some(&(part, _)) = below.next()
            && below.all(|&(other, _)| other == part)
        {
            out.push((
                part,
                Fig {
                    kind: FigureKind::Photo,
                    bx: img,
                    caption: None,
                    credit: None,
                },
            ));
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

/// 优先选图内或正下方的说明，其次是侧边和上方。同一方向选最近的。
fn caption_rank(img: Bx, b: Bx, lines: usize) -> Option<(u8, i32)> {
    let dx = (b.x0 - img.x1).max(img.x0 - b.x1);
    let aligned = b.x_overlap_ratio(&img) > 0.5;
    let (rank, gap) = if b.x_overlap(&img) > b.w() * 0.5 && b.y0 >= img.y0 && b.y0 < img.y1 {
        (3, 0.0)
    } else if aligned && (-3.0..24.0).contains(&(b.y0 - img.y1)) {
        let gap = b.y0 - img.y1;
        (if gap < b.h() { 3 } else { 1 }, gap)
    } else if (-3.0..16.0).contains(&dx)
        && b.y_overlap(&img) > b.h().min(img.h()) * 0.5
        && (lines > 1 || b.y0 < img.cy())
    {
        (2, dx)
    } else if aligned && (-3.0..14.0).contains(&(img.y0 - b.y1)) {
        (1, img.y0 - b.y1)
    } else {
        return None;
    };
    Some((rank, -(gap.abs() * 10.0).round() as i32))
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
    let mut below = layout.modules.iter().filter(|m| {
        (-10.0..70.0).contains(&(m.head.y0 - b.y1))
            && m.head.x_overlap(&b) > 0.0
            && !layout.parts[m.part].chunks.is_empty()
    });
    // 同一排有多篇短讯时，不能仅按标题出现顺序把跨栏照片给其中一篇。
    let first = below.clone().min_by(|a, c| a.head.y0.total_cmp(&c.head.y0));
    let below =
        first.filter(|d| !below.any(|m| m.part != d.part && (m.head.y0 - d.head.y0).abs() < 4.0));
    let covered_text = cover.is_some_and(|m| {
        m.head.x_overlap(&b) > 0.0
            && layout.parts[m.part]
                .chunks
                .iter()
                .any(|c| c.bx.y1 > b.y0 + 10.0)
    });
    match (cover, below) {
        (Some(c), _) if covered_text => Some(c.part),
        (_, Some(d)) => Some(d.part),
        (c, None) => c.map(|m| m.part),
    }
}
