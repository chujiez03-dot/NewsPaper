//! 框选取字：先取文字层，框内没有文字或乱码时才用 Windows OCR 识别框内图像。
//! 不写任何文件，不改导入结果。

use crate::pdf::{self, Glyph};
use crate::{Bitmap, OCR_DPI, Result, classify, ocr, spread, text};
use duibao_contracts::common::Rect;
use duibao_contracts::page::{SpreadHalf, TextLine};
use pdfium_render::prelude::*;

/// 取字结果的状态；界面按它决定显示文字还是提示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionTextKind {
    /// 取到了文字。
    Text,
    /// 没有可取的文字（空白、图片里也没认出字）。
    Empty,
    /// 有文字但明显是乱码，OCR 也没救回来。
    Garbled,
    /// 需要 OCR，但这台电脑用不了（没装英文识别语言等）。
    OcrUnavailable,
}

/// 文字从哪来；OCR 的结果可能有错字，界面要提醒。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionSource {
    TextLayer,
    Ocr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionText {
    pub text: String,
    pub kind: RegionTextKind,
    pub source: RegionSource,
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
    let layer = classify_text(tidy(&text::lines(&picked)), RegionSource::TextLayer);
    if layer.kind == RegionTextKind::Text {
        return Ok(layer);
    }
    ocr_fallback(&page, half, rect, layer)
}

/// OCR 要求的最小边（像素），太小的框先放大再识别。
const MIN_OCR_PX: f32 = 48.0;

/// 文字层没有可用的字：把框内渲染成图交给 OCR。位图用完即丢。
fn ocr_fallback(
    page: &PdfPage,
    half: Option<SpreadHalf>,
    rect: Rect,
    layer: RegionText,
) -> Result<RegionText> {
    let offset = match half {
        Some(SpreadHalf::Right) => page.width().value / 2.0,
        _ => 0.0,
    };
    let region = Rect {
        x: rect.x + offset,
        ..rect
    };
    let (longest, shortest) = (
        region.width.max(region.height).max(1.0),
        region.width.min(region.height).max(1.0),
    );
    let scale = (OCR_DPI / 72.0)
        .max(MIN_OCR_PX / shortest)
        .min(ocr::max_dimension() as f32 / longest);
    let bitmap = pdf::render(page, region, scale)?;
    // 空白处不必识别，也不能因此提示「没装识别语言」
    if is_blank(&bitmap) {
        return Ok(layer);
    }
    Ok(match ocr::recognize(&bitmap, scale) {
        Some(lines) => classify_text(tidy(&lines), RegionSource::Ocr),
        None => RegionText {
            text: String::new(),
            kind: RegionTextKind::OcrUnavailable,
            source: RegionSource::Ocr,
        },
    })
}

/// 几乎没有深色像素（页面空白或只有极淡的底纹）。
fn is_blank(bitmap: &Bitmap) -> bool {
    let dark = bitmap
        .rgba
        .chunks_exact(4)
        .filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 600)
        .count();
    dark < (bitmap.rgba.len() / 4 / 5000).max(4)
}

fn classify_text(text: String, source: RegionSource) -> RegionText {
    let kind = if text.trim().is_empty() {
        RegionTextKind::Empty
    } else if looks_garbled(&text) {
        RegionTextKind::Garbled
    } else {
        RegionTextKind::Text
    };
    RegionText { text, kind, source }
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
        assert_eq!(classify_text(String::new(), RegionSource::TextLayer).kind, RegionTextKind::Empty);
        assert_eq!(classify_text("  \n ".into(), RegionSource::TextLayer).kind, RegionTextKind::Empty);
        assert_eq!(classify_text("\u{fffd}\u{fffd}a".into(), RegionSource::TextLayer).kind, RegionTextKind::Garbled);
        assert_eq!(classify_text("Plain words.".into(), RegionSource::TextLayer).kind, RegionTextKind::Text);
    }
}
