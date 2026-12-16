//! 把一篇文章各栏的行合成段落。

use crate::columns::{ChunkKind, Part, private_use};
use crate::geom::Bx;
use crate::text::{Dict, ends_sentence};
use duibao_contracts::article::{Paragraph, ParagraphKind};
use duibao_contracts::common::SourceRegion;

struct Draft {
    kind: ParagraphKind,
    text: String,
    regions: Vec<(String, Bx)>,
}

impl Draft {
    fn cover(&mut self, chunk: usize, last: &mut Option<usize>, label: &str, bx: Bx) {
        match self.regions.last_mut() {
            Some(r) if *last == Some(chunk) => r.1 = r.1.union(&bx),
            _ => self.regions.push((label.to_string(), bx)),
        }
        *last = Some(chunk);
    }
}

pub(crate) fn paragraphs(parts: &[Part], dict: &Dict) -> Vec<Paragraph> {
    let mut out: Vec<Draft> = Vec::new();
    let mut last_chunk = None;
    let mut prev_short = false;
    for (n, chunk) in parts.iter().flat_map(|p| &p.chunks).enumerate() {
        if chunk.kind == ChunkKind::Subhead {
            let mut text = String::new();
            chunk
                .lines
                .iter()
                .for_each(|l| dict.append(&mut text, &l.text));
            out.push(Draft {
                kind: ParagraphKind::Subhead,
                text,
                regions: vec![(chunk.label.clone(), chunk.bx)],
            });
            last_chunk = None;
            continue;
        }
        // 栏的左右边：出现最多的行首，和最靠右的行尾
        let left = common_left(chunk.lines.iter().map(|l| l.bx.x0));
        let right = chunk.lines.iter().map(|l| l.bx.x1).fold(0.0, f32::max);
        // 首字下沉接到前几行里第一个小写开头的行（前面可能还有电头）
        let dateline = chunk.lines.first().is_some_and(|l| {
            let word = l.text.split_whitespace().next().unwrap_or("");
            word.starts_with(char::is_uppercase) && word.chars().any(char::is_lowercase)
        });
        let cap_line = chunk
            .lines
            .iter()
            .take(3)
            .position(|l| dateline && l.text.starts_with(char::is_lowercase))
            .unwrap_or(0);
        for (i, line) in chunk.lines.iter().enumerate() {
            // 绕图时行首逐行移动，用相邻行作基准
            let base = if i == 0 {
                left
            } else {
                let before = chunk.lines[i - 1].bx.x0;
                chunk
                    .lines
                    .get(i + 1)
                    .map_or(before.min(left.max(before - 12.0)), |next| {
                        before.min(next.bx.x0)
                    })
            };
            let indent = line.bx.x0 - base;
            let ended = out.last().is_some_and(|d| ends_sentence(&d.text)) || prev_short;
            let item = line.text.starts_with('◆') || line.text.starts_with('•');
            // 首字下沉旁边那几行缩进不是另起一段
            let beside_cap = chunk.drop_cap.is_some() && i > 0 && i < 4;
            let new = out.last().is_none_or(|d| d.kind == ParagraphKind::Subhead)
                || item
                || (!beside_cap
                    && (4.5..24.0).contains(&indent)
                    && ended
                    && !line.text.starts_with(char::is_lowercase));
            prev_short = line.bx.x1 < right - 14.0;
            let text = line
                .text
                .trim_start_matches(|c: char| c == '◆' || c == '•' || private_use(c))
                .trim();
            if new {
                out.push(Draft {
                    kind: if item {
                        ParagraphKind::ListItem
                    } else {
                        ParagraphKind::Body
                    },
                    text: String::new(),
                    regions: Vec::new(),
                });
                last_chunk = None;
            }
            let draft = out.last_mut().unwrap();
            match &chunk.drop_cap {
                Some(cap) if i == cap_line => {
                    dict.append(&mut draft.text, &format!("{cap}{text}"));
                }
                _ => dict.append(&mut draft.text, text),
            }
            draft.cover(n, &mut last_chunk, &chunk.label, line.bx);
        }
    }
    out.into_iter()
        .filter(|d| !d.text.is_empty())
        .enumerate()
        .map(|(i, d)| Paragraph {
            id: format!("p{}", i + 1),
            kind: d.kind,
            text: d.text,
            regions: d
                .regions
                .into_iter()
                .map(|(page_label, bx)| SourceRegion {
                    page_label,
                    rect: bx.rect(),
                })
                .collect(),
        })
        .collect()
}

fn common_left(xs: impl Iterator<Item = f32>) -> f32 {
    let xs: Vec<f32> = xs.collect();
    xs.iter()
        .map(|&x| {
            let n = xs.iter().filter(|&&y| (y - x).abs() < 1.0).count();
            (n, x)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)))
        .map_or(0.0, |e| e.1)
}
