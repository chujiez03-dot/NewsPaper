//! 框选取字：只读文字层，取框内字符并整理成可复制的文字。不写任何文件，不改导入结果。

use crate::pdf::{self, Glyph};
use crate::{Result, classify, spread, text};
use duibao_contracts::common::Rect;
use duibao_contracts::page::{SpreadHalf, TextLine};
use pdfium_render::prelude::*;

/// 取字结果的状态；界面按它决定显示文字还是提示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionTextKind {
    /// 取到了文字。
    Text,
    /// 框内没有文字层文字（空白、图片、被忽略的斜排水印）。
    Empty,
    /// 有文字但明显是乱码。
    Garbled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionText {
    pub text: String,
    pub kind: RegionTextKind,
}

/// 第 `ordinal` 个页面（跨页算两页）在 PDF 里的位置，和导入时的拆分规则一致。
pub(crate) fn locate(
    document: &PdfDocument,
    ordinal: u32,
) -> Result<Option<(u32, Option<SpreadHalf>)>> {
    let mut seen = 0u32;
    let mut normal = 0.0;
    for (index, page) in document.pages().iter().enumerate() {
        let bounds = page.boundaries().bounding()?.bounds;
        let width = bounds.right().value - bounds.left().value;
        if index == 0 {
            normal = width;
        }
        let parts = if spread::is_spread(width, normal) { 2 } else { 1 };
        if ordinal < seen + parts {
            let half = (parts == 2).then_some(if ordinal == seen {
                SpreadHalf::Left
            } else {
                SpreadHalf::Right
            });
            return Ok(Some((index as u32, half)));
        }
        seen += parts;
    }
    Ok(None)
}

/// `rect`：该页面（跨页时为半页）里的坐标，单位 pt，原点在左上角。
pub(crate) fn extract(
    document: &PdfDocument,
    pdf_page_index: u32,
    half: Option<SpreadHalf>,
    rect: Rect,
) -> Result<RegionText> {
    let page = document.pages().get(pdf_page_index as i32)?;
    let mut raw = pdf::extract(&page)?;
    if let Some(side) = half {
        raw = spread::split(raw)
            .into_iter()
            .find(|(h, _)| *h == side)
            .map(|(_, part)| part)
            .expect("跨页拆成左右两半");
    }

    // 字符中心落在框内才算；斜排、竖排的水印和署名不取。词间空格跟随前一个字符。
    let mut inside = false;
    let mut picked: Vec<Glyph> = Vec::new();
    for g in &raw.glyphs {
        if g.ch != ' ' {
            let (cx, cy) = (g.rect.x + g.rect.width / 2.0, g.rect.y + g.rect.height / 2.0);
            inside = g.rotation == 0.0
                && cx >= rect.x
                && cx <= rect.x + rect.width
                && cy >= rect.y
                && cy <= rect.y + rect.height;
        }
        if inside {
            picked.push(g.clone());
        }
    }
    Ok(classify_text(tidy(&text::lines(&picked))))
}

fn classify_text(text: String) -> RegionText {
    let kind = if text.trim().is_empty() {
        RegionTextKind::Empty
    } else if looks_garbled(&text) {
        RegionTextKind::Garbled
    } else {
        RegionTextKind::Text
    };
    RegionText { text, kind }
}

/// 整页的乱码判断要求 50 个字以上；框选的文字常常很短，补一条坏字符比例。
fn looks_garbled(text: &str) -> bool {
    let total = text.chars().filter(|c| !c.is_whitespace()).count();
    let bad = text
        .chars()
        .filter(|c| matches!(c, '\u{fffd}' | '\u{80}'..='\u{9f}' | '\u{e000}'..='\u{f8ff}'))
        .count();
    bad * 10 > total || classify::is_garbled(text)
}

fn line_text(line: &TextLine) -> String {
    let joined: String = line.spans.iter().map(|s| s.text.as_str()).collect();
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn line_size(line: &TextLine) -> f32 {
    line.spans.iter().map(|s| s.size_pt).fold(0.0, f32::max)
}

/// `next` 是否另起一段：不在上一行下方（换栏、乱序）、行距明显变大、字号明显不同。
fn starts_paragraph(prev: &TextLine, next: &TextLine) -> bool {
    let height = prev.rect.height.min(next.rect.height).max(1.0);
    let center = |l: &TextLine| l.rect.y + l.rect.height / 2.0;
    if center(next) < center(prev) + height * 0.5 {
        return true;
    }
    let gap = next.rect.y - (prev.rect.y + prev.rect.height);
    let (a, b) = (line_size(prev), line_size(next));
    gap > height * 0.5 || a.max(b) > a.min(b) * 1.25
}

/// 同段换行接成空格；行尾连字符断开且后面是小写字母时合回单词；段落之间留一个空行。
fn tidy(lines: &[TextLine]) -> String {
    let mut out = String::new();
    let mut prev: Option<&TextLine> = None;
    for line in lines {
        let text = line_text(line);
        if text.is_empty() {
            continue;
        }
        match prev {
            None => {}
            Some(p) if starts_paragraph(p, line) => out.push_str("\n\n"),
            Some(_) => {
                let broken_word = out.ends_with('-')
                    && out.chars().rev().nth(1).is_some_and(char::is_alphabetic)
                    && text.chars().next().is_some_and(char::is_lowercase);
                if broken_word {
                    out.pop();
                } else {
                    out.push(' ');
                }
            }
        }
        out.push_str(&text);
        prev = Some(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use duibao_contracts::page::TextSpan;

    fn line(text: &str, y: f32, size: f32) -> TextLine {
        let rect = Rect {
            x: 10.0,
            y,
            width: 100.0,
            height: size * 1.1,
        };
        TextLine {
            rect,
            spans: vec![TextSpan {
                text: text.into(),
                rect,
                font: "F".into(),
                size_pt: size,
                color: "#000000".into(),
                rotation_deg: 0.0,
            }],
        }
    }

    #[test]
    fn lines_in_one_paragraph_join_with_spaces() {
        let lines = [line("the cat", 100.0, 9.0), line("sat down", 110.0, 9.0)];
        assert_eq!(tidy(&lines), "the cat sat down");
    }

    #[test]
    fn broken_word_is_rejoined_only_before_lowercase() {
        let lines = [line("an inter-", 100.0, 9.0), line("national deal", 110.0, 9.0)];
        assert_eq!(tidy(&lines), "an international deal");
        let lines = [line("sent to the U.S.-", 100.0, 9.0), line("Mexico border", 110.0, 9.0)];
        assert_eq!(tidy(&lines), "sent to the U.S.- Mexico border");
        let lines = [line("a dash -", 100.0, 9.0), line("alone", 110.0, 9.0)];
        assert_eq!(tidy(&lines), "a dash - alone");
    }

    #[test]
    fn big_gap_keeps_a_blank_line() {
        let lines = [line("first", 100.0, 9.0), line("second", 125.0, 9.0)];
        assert_eq!(tidy(&lines), "first\n\nsecond");
    }

    #[test]
    fn jumping_back_up_starts_a_new_paragraph() {
        // 换栏：下一行比上一行高
        let lines = [line("left bottom", 200.0, 9.0), line("right top", 100.0, 9.0)];
        assert_eq!(tidy(&lines), "left bottom\n\nright top");
    }

    #[test]
    fn empty_and_garbled_are_told_apart() {
        assert_eq!(classify_text(String::new()).kind, RegionTextKind::Empty);
        assert_eq!(classify_text("  \n ".into()).kind, RegionTextKind::Empty);
        assert_eq!(classify_text("\u{fffd}\u{fffd}a".into()).kind, RegionTextKind::Garbled);
        assert_eq!(classify_text("Plain words.".into()).kind, RegionTextKind::Text);
    }
}
