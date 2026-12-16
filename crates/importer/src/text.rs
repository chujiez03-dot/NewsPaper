//! 字符 → span → 行 → 块。只按几何距离聚合，不分栏（那是 M2 的事）。

use crate::pdf::Glyph;
use duibao_contracts::common::Rect;
use duibao_contracts::page::{TextBlock, TextLine, TextSpan};

pub(crate) fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

/// `next` 是否紧接着 `prev` 排在同一行。
fn same_line(prev: &Glyph, next: &Glyph) -> bool {
    if prev.rotation != next.rotation {
        return false;
    }
    // 斜排、竖排文字（水印等）不按水平基线判断
    if next.rotation != 0.0 {
        return prev.font == next.font && prev.size == next.size;
    }
    let small = prev.size.min(next.size).max(1.0);
    let large = prev.size.max(next.size);
    if large > small * 2.0 {
        return false; // 首字放大单独成行
    }
    let center = |r: Rect| r.y + r.height / 2.0;
    let gap = next.rect.x - (prev.rect.x + prev.rect.width);
    // 栏间距约等于一个字号，超过就断开，宁可多断不可跨栏
    (center(prev.rect) - center(next.rect)).abs() < small * 0.5 && gap < small * 0.9 && gap > -large
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn build_line(glyphs: &[&Glyph]) -> TextLine {
    let mut spans: Vec<TextSpan> = Vec::new();
    let mut style: Option<&Glyph> = None;
    for &g in glyphs {
        if g.ch == ' ' {
            if let Some(span) = spans.last_mut() {
                span.text.push(' ');
            }
            continue;
        }
        let same = style.is_some_and(|s| {
            s.font == g.font && s.size == g.size && s.color == g.color && s.rotation == g.rotation
        });
        match spans.last_mut() {
            Some(span) if same => {
                span.text.push(g.ch);
                span.rect = union(span.rect, g.rect);
            }
            _ => spans.push(TextSpan {
                text: g.ch.to_string(),
                rect: g.rect,
                font: g.font.clone(),
                size_pt: (g.size * 100.0).round() / 100.0,
                color: hex(g.color),
                rotation_deg: g.rotation,
            }),
        }
        style = Some(g);
    }
    let rect = spans
        .iter()
        .map(|s| s.rect)
        .reduce(union)
        .expect("行内至少有一个字符");
    TextLine { rect, spans }
}

/// 按内容流顺序把字符切成行。
pub(crate) fn lines(glyphs: &[Glyph]) -> Vec<TextLine> {
    let mut out = Vec::new();
    let mut current: Vec<&Glyph> = Vec::new();
    let mut last: Option<&Glyph> = None; // 上一个非空格字符
    for g in glyphs {
        if g.ch == ' ' {
            if current.last().is_some_and(|c| c.ch != ' ') {
                current.push(g);
            }
            continue;
        }
        if let Some(prev) = last
            && !same_line(prev, g)
        {
            push_line(&mut out, &mut current);
        }
        current.push(g);
        last = Some(g);
    }
    push_line(&mut out, &mut current);
    out
}

fn push_line(out: &mut Vec<TextLine>, current: &mut Vec<&Glyph>) {
    while current.last().is_some_and(|g| g.ch == ' ') {
        current.pop();
    }
    if !current.is_empty() {
        out.push(build_line(current));
        current.clear();
    }
}

fn line_size(line: &TextLine) -> f32 {
    line.spans.iter().map(|s| s.size_pt).fold(0.0, f32::max)
}

/// 上下紧邻、水平重叠、字号相近的行归为一块。
pub(crate) fn blocks(lines: Vec<TextLine>) -> Vec<TextBlock> {
    let mut blocks: Vec<TextBlock> = Vec::new();
    for line in lines {
        let r = line.rect;
        let size = line_size(&line);
        let level = line.spans[0].rotation_deg == 0.0;
        // 从新到旧找：正文流里要接的块几乎总是最后几个
        let target = blocks.iter_mut().rev().find(|b| {
            let last = b.lines.last().expect("块内至少一行");
            let gap = r.y - (last.rect.y + last.rect.height);
            let overlap = (r.x + r.width).min(b.rect.x + b.rect.width) - r.x.max(b.rect.x);
            let other = line_size(last);
            level
                && last.spans[0].rotation_deg == 0.0
                && gap > -0.5 * r.height
                && gap < 0.8 * r.height
                && overlap > 0.3 * r.width.min(b.rect.width)
                && size.max(other) < size.min(other) * 1.25
        });
        match target {
            Some(block) => {
                block.rect = union(block.rect, r);
                block.lines.push(line);
            }
            None => blocks.push(TextBlock {
                id: format!("b{}", blocks.len() + 1),
                rect: r,
                lines: vec![line],
            }),
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: f32, y: f32, size: f32) -> Vec<Glyph> {
        text.chars()
            .enumerate()
            .map(|(i, ch)| Glyph {
                ch,
                rect: Rect {
                    x: x + i as f32 * size * 0.5,
                    y,
                    width: size * 0.5,
                    height: size,
                },
                font: "ExchangeBook".into(),
                size,
                color: [0; 3],
                rotation: 0.0,
            })
            .collect()
    }

    fn texts(lines: &[TextLine]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn column_gutter_splits_line_but_word_space_does_not() {
        let mut g = word("the", 10.0, 100.0, 8.5);
        g.push(Glyph::space());
        g.extend(word("cat", 25.0, 100.0, 8.5));
        // 同一基线、隔了一个栏间距
        g.extend(word("next", 46.0, 100.0, 8.5));
        assert_eq!(texts(&lines(&g)), ["the cat", "next"]);
    }

    #[test]
    fn drop_cap_is_its_own_line() {
        let mut g = word("A", 10.0, 100.0, 70.0);
        g.extend(word("fter", 45.0, 100.0, 8.5));
        assert_eq!(texts(&lines(&g)), ["A", "fter"]);
    }

    #[test]
    fn adjacent_lines_form_a_block_and_headline_stays_apart() {
        let mut g = word("Headline", 10.0, 70.0, 24.0);
        g.extend(word("first line here", 10.0, 100.0, 8.5));
        g.extend(word("second line her", 10.0, 109.0, 8.5));
        g.extend(word("other column xx", 140.0, 109.0, 8.5));
        let blocks = blocks(lines(&g));
        let sizes: Vec<usize> = blocks.iter().map(|b| b.lines.len()).collect();
        assert_eq!(sizes, [1, 2, 1]);
        assert_eq!(blocks[2].id, "b3");
    }
}
