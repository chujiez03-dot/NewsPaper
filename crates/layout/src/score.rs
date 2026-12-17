//! 置信度和低分原因。低于 0.7 时界面显示小黄点。

use crate::text::ends_sentence;
use duibao_contracts::article::{Paragraph, ParagraphKind};

/// 读者来信末尾的署名和地址（"姓名 单位 城市, 州"）：最后一句之后只剩大写开头的词（可夹 of、for 之类）。
fn ends_with_signature(text: &str) -> bool {
    const SMALL: [&str; 8] = ["of", "for", "and", "the", "at", "in", "on", "&"];
    let Some(cut) = text.rfind(['.', '?', '!', '”', '"', '’']) else {
        return false;
    };
    let tail = text[cut..].trim_start_matches(|c: char| !c.is_whitespace()).trim();
    let words: Vec<&str> = tail.split_whitespace().collect();
    (2..=16).contains(&words.len())
        && words.iter().all(|w| {
            w.starts_with(char::is_uppercase) || SMALL.contains(&w.to_ascii_lowercase().as_str())
        })
}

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
        !ends_sentence(tail) && !tail.contains('—') && !ends_with_signature(tail)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn warnings_for(text: &str) -> Vec<String> {
        let p = Paragraph {
            id: "p1".into(),
            kind: ParagraphKind::Body,
            text: text.into(),
            regions: Vec::new(),
        };
        let mut warnings = Vec::new();
        confidence(&[p], 200, false, &mut warnings);
        warnings
    }

    #[test]
    fn letter_signature_is_not_a_truncated_end() {
        let letter = "The harbor plan is sound and ought to pass. Jane Q. Doe Institute for Harbor Studies Springfield, Ohio";
        assert!(!warnings_for(letter).contains(&"truncated_end".to_string()));
    }

    #[test]
    fn letter_signature_without_a_state_or_with_a_short_tail() {
        for letter in [
            "The harbor plan is sound. Jane Doe Institute of Harbor Studies Springfield",
            "The harbor plan is sound and ought to pass. Springfield, Ohio",
        ] {
            assert!(!warnings_for(letter).contains(&"truncated_end".to_string()), "{letter}");
        }
    }

    #[test]
    fn really_cut_text_still_warns() {
        for cut in [
            "The harbor plan is sound and ought to pass. The boats went out and the",
            "The harbor plan is sound. Many of the Boats Went Out Together, but the",
        ] {
            assert!(warnings_for(cut).contains(&"truncated_end".to_string()), "{cut}");
        }
    }
}
