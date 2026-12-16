//! 置信度和低分原因。低于 0.7 时界面显示小黄点。

use crate::text::ends_sentence;
use duibao_contracts::article::{Paragraph, ParagraphKind};

pub(crate) fn confidence(
    paragraphs: &[Paragraph],
    words: u32,
    ocr: bool,
    warnings: &mut Vec<String>,
) -> f32 {
    let body: Vec<&Paragraph> = paragraphs
        .iter()
        .filter(|p| p.kind == ParagraphKind::Body)
        .collect();
    let broken = body
        .windows(2)
        .any(|w| !ends_sentence(&w[0].text) && w[1].text.starts_with(char::is_lowercase));
    let truncated = body.last().is_some_and(|p| {
        let tail = p.text.trim_end();
        !ends_sentence(tail) && !tail.contains('—')
    });
    if broken {
        warnings.push("broken_sentence".into());
    }
    if truncated {
        warnings.push("truncated_end".into());
    }
    if words < 60 {
        warnings.push("very_short".into());
    }
    if ocr {
        warnings.push("ocr".into());
    }
    warnings.sort();
    warnings.dedup();
    let penalty: f32 = warnings
        .iter()
        .map(|w| match w.as_str() {
            "jump_unmatched" => 0.4,
            "broken_sentence" | "truncated_end" | "ocr" => 0.2,
            "very_short" => 0.15,
            _ => 0.05,
        })
        .sum();
    (1.0 - penalty).clamp(0.0, 1.0)
}
