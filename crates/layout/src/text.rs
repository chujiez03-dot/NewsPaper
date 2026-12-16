//! 行尾断词、署名人名、slug。

use std::collections::HashSet;

/// SCOWL 词表（版权声明见文件头）。
const WORDS: &str = include_str!("../data/words.txt");

pub(crate) struct Dict {
    words: HashSet<String>,
    /// 本期正文里完整出现过的词（含带连字符的复合词和人名）
    seen: HashSet<String>,
}

fn normal(word: &str) -> String {
    let w = word
        .trim_matches(|c: char| !c.is_alphabetic())
        .replace('’', "'")
        .to_lowercase();
    w.strip_suffix("'s").map(str::to_string).unwrap_or(w)
}

impl Dict {
    pub fn new<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let words = WORDS
            .lines()
            .skip_while(|l| *l != "---")
            .skip(1)
            .map(normal)
            .collect();
        let mut seen = HashSet::new();
        for line in lines {
            let parts: Vec<&str> = line.split([' ', '—']).collect();
            // 行首、行尾的词可能是半个词
            for w in parts.iter().skip(1).take(parts.len().saturating_sub(2)) {
                seen.insert(normal(w));
            }
        }
        Dict { words, seen }
    }

    fn known(&self, w: &str) -> bool {
        self.words.contains(w) || self.seen.contains(w)
    }

    /// 把下一行接到 `acc` 后面，处理行尾连字符。
    pub fn append(&self, acc: &mut String, next: &str) {
        if acc.is_empty() {
            acc.push_str(next);
            return;
        }
        if acc.ends_with('—') || acc.ends_with('/') || next.starts_with('—') {
            acc.push_str(next);
            return;
        }
        let Some(stem) = acc.strip_suffix('-').filter(|s| !s.ends_with(' ')) else {
            acc.push(' ');
            acc.push_str(next);
            return;
        };
        let left = stem
            .rsplit(|c: char| !(c.is_alphabetic() || c == '-' || c == '’'))
            .next()
            .unwrap_or("");
        let right = next
            .split(|c: char| !(c.is_alphabetic() || c == '’'))
            .next()
            .unwrap_or("");
        if !right.is_empty() && !left.is_empty() && self.drop_hyphen(left, right) {
            acc.pop();
        }
        acc.push_str(next);
    }

    fn drop_hyphen(&self, left: &str, right: &str) -> bool {
        let lower_next = right.starts_with(char::is_lowercase);
        let joined = normal(&format!("{left}{right}"));
        let hyphened = normal(&format!("{left}-{right}"));
        if self.seen.contains(&hyphened) {
            return false;
        }
        if !lower_next {
            // 大写开头：只有苏格兰式人名或本期见过的整词才合并
            return left.ends_with("Mc") || self.seen.contains(&joined);
        }
        if left.contains('-') {
            return false;
        }
        self.known(&joined) || !(self.known(&normal(left)) && self.known(&normal(right)))
    }
}

/// "By Pat Example AND ..." → 人名列表。
pub(crate) fn authors(byline: &str) -> Vec<String> {
    let t = byline.trim();
    let rest = match t.get(..3) {
        Some(p) if p.eq_ignore_ascii_case("by ") => &t[3..],
        _ => t,
    };
    rest.replace(" AND ", ",")
        .replace(" and ", ",")
        .replace('&', ",")
        .split(',')
        .map(str::trim)
        .filter(|s| s.len() > 1 && !s.eq_ignore_ascii_case("and"))
        .map(name_case)
        .collect()
}

fn name_case(name: &str) -> String {
    if name.chars().any(char::is_lowercase) {
        return name.to_string();
    }
    let mut out = String::new();
    let mut start = true;
    for c in name.chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        start = !c.is_alphabetic();
        // O’Brien、McCabe
        if c.is_alphabetic() && (out.ends_with("Mc") && out.len() >= 2) {
            start = true;
        }
    }
    out
}

pub(crate) fn slug(label: &str, title: &str) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !matches!(c, '’' | '\'' | '‘'))
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().take(8).collect();
    format!("{label}-{}", words.join("-"))
}

/// 句子是否在这里结束。
pub(crate) fn ends_sentence(text: &str) -> bool {
    let t = text.trim_end();
    // 短讯末尾的署名 "—Jane Doe"
    let signed = t.rsplit_once('—').is_some_and(|(before, name)| {
        before.trim_end().ends_with(['.', '”', '"']) && name.len() < 40
    });
    signed || t.ends_with(['.', '?', '!', '”', '"', ':', ')', '…', '’'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(a: &str, b: &str) -> String {
        let dict = Dict::new(["the head-count rose at McExample today"]);
        let mut s = a.to_string();
        dict.append(&mut s, b);
        s
    }

    #[test]
    fn hyphenation() {
        assert_eq!(join("for a sec-", "ond time"), "for a second time");
        assert_eq!(join("told Mc-", "Example"), "told McExample");
        assert_eq!(join("steady head-", "count"), "steady head-count");
        assert_eq!(join("the U.S.-", "China talks"), "the U.S.-China talks");
    }

    #[test]
    fn byline_names() {
        assert_eq!(
            authors("BY Pat Example AND Lee-Ann Sample"),
            ["Pat Example", "Lee-Ann Sample"]
        );
        assert_eq!(authors("By Sam O’McCabe"), ["Sam O’McCabe"]);
    }
}
