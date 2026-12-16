//! 按原文片段和前后文，在（重新识别后的）段落里重新定位。
//!
//! 比较时把连续空白和段落边界都当成一个空格；返回的偏移按原段落的 Unicode 码点计。

use duibao_contracts::article::Paragraph;

/// 一篇文章拼成的字符串，每个字符记着自己原来在哪。
pub(crate) struct Doc {
    chars: Vec<char>,
    /// (段落序号, 段内码点偏移)
    at: Vec<(usize, u32)>,
    ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Anchor {
    pub start_pid: String,
    pub start_offset: u32,
    pub end_pid: String,
    pub end_offset: u32,
    /// 前后文吻合的字符数
    pub context: usize,
    /// 离原段落多远，只用来在多处相同时挑一处
    pub distance: usize,
}

/// 短于这个长度、前后文又几乎对不上的匹配不可信。
const SELF_EVIDENT: usize = 20;
const MIN_CONTEXT: usize = 4;

fn normalize(s: &str) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(s.len());
    for c in s.chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if out.last() != Some(&' ') {
            out.push(' ');
        }
    }
    out
}

impl Doc {
    pub fn new(paragraphs: &[Paragraph]) -> Self {
        let mut doc = Doc {
            chars: Vec::new(),
            at: Vec::new(),
            ids: paragraphs.iter().map(|p| p.id.clone()).collect(),
        };
        for (i, p) in paragraphs.iter().enumerate() {
            if i > 0 {
                doc.push(' ', (i, 0));
            }
            for (offset, c) in p.text.chars().enumerate() {
                let c = if c.is_whitespace() { ' ' } else { c };
                doc.push(c, (i, offset as u32));
            }
        }
        doc
    }

    fn push(&mut self, c: char, at: (usize, u32)) {
        if c != ' ' || self.chars.last() != Some(&' ') {
            self.chars.push(c);
            self.at.push(at);
        }
    }

    /// 找 `quote` 最合适的一处。`near` 是原来的段落序号。
    pub fn find(&self, quote: &str, prefix: &str, suffix: &str, near: usize) -> Option<Anchor> {
        let needle = normalize(quote.trim());
        if needle.is_empty() || needle.len() > self.chars.len() {
            return None;
        }
        let prefix = normalize(prefix);
        let suffix = normalize(suffix);
        let mut best: Option<Anchor> = None;
        for start in 0..=self.chars.len() - needle.len() {
            let end = start + needle.len();
            if self.chars[start..end] != needle[..] {
                continue;
            }
            let before = self.chars[..start]
                .iter()
                .rev()
                .zip(prefix.iter().rev())
                .take_while(|(a, b)| a == b)
                .count();
            let after = self.chars[end..]
                .iter()
                .zip(&suffix)
                .take_while(|(a, b)| a == b)
                .count();
            let context = before + after;
            let distance = self.at[start].0.abs_diff(near);
            let better = best.as_ref().is_none_or(|b| {
                context > b.context || (context == b.context && distance < b.distance)
            });
            if better {
                let (first, last) = (self.at[start], self.at[end - 1]);
                best = Some(Anchor {
                    start_pid: self.ids[first.0].clone(),
                    start_offset: first.1,
                    end_pid: self.ids[last.0].clone(),
                    end_offset: last.1 + 1,
                    context,
                    distance,
                });
            }
        }
        best.filter(|b| needle.len() >= SELF_EVIDENT || b.context >= MIN_CONTEXT)
    }
}
