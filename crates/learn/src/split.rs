//! 长句拆分。接口 [`SentenceSplitter`] 可以换实现（以后可接 UDPipe）；
//! 现在的 [`RuleSplitter`] 只看标点和少数引导词，拿不准的地方一律不拆。
//!
//! 约定：各段的 `text` 按顺序拼起来必须和原句一字不差（空白也算）。
//! 界面显示时自行去掉首尾空白。

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// 主句
    Main,
    /// 并列的分句（分号、but、and 加新主语）
    Coordinate,
    /// 从句（which、because 等引出）
    Clause,
    /// 破折号夹着的插入语
    Aside,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Segment {
    pub text: String,
    /// 缩进层级：0 主干，1 从句或插入语
    pub level: u8,
    pub kind: Kind,
}

pub trait SentenceSplitter {
    /// 拆一个句子。拆不出来或拿不准就返回一段（整句）。
    fn split(&self, sentence: &str) -> Vec<Segment>;
}

fn whole(s: &str) -> Vec<Segment> {
    vec![Segment {
        text: s.to_string(),
        level: 0,
        kind: Kind::Main,
    }]
}

/// 调用实现并检查约定；实现出错（拼不回原句、有空段、层级超限）时退回整句，不让错误拆分流到界面。
pub fn split_checked(splitter: &dyn SentenceSplitter, sentence: &str) -> Vec<Segment> {
    let parts = splitter.split(sentence);
    let joined: String = parts.iter().map(|p| p.text.as_str()).collect();
    let sound = joined == sentence
        && parts.iter().all(|p| !p.text.trim().is_empty() && p.level <= 1);
    if sound { parts } else { whole(sentence) }
}

/// 一段文字（可能含几个句子）逐句拆分；返回的句子拼起来等于原文。
pub fn split_text(splitter: &dyn SentenceSplitter, text: &str) -> Vec<Vec<Segment>> {
    crate::sentence::sentences(text)
        .iter()
        .map(|s| split_checked(splitter, s))
        .collect()
}

// ---- 规则版 ----

/// 少于这么多词的句子不拆
const MIN_WORDS: usize = 10;
/// 拆出来的每段至少这么多词，否则并回相邻的一段
const MIN_SEGMENT: usize = 3;

const LEAD: [&str; 9] = [
    "because", "although", "though", "while", "if", "when", "unless", "whereas", "since",
];
const RELATIVE: [&str; 4] = ["which", "who", "whom", "whose"];
/// 逗号后引出从句的连词；从句一直算到句末
const ADVERBIAL: [&str; 7] = [
    "although", "though", "because", "whereas", "unless", "while", "where",
];
const NO_COMMA: [&str; 4] = ["because", "although", "though", "whereas"];
/// 逗号后 and / or 要跟这些词才当作新分句的开头
const SUBJECT: [&str; 20] = [
    "he", "she", "it", "they", "we", "i", "you", "the", "a", "an", "this", "that", "these", "those",
    "his", "her", "its", "their", "our", "there",
];

fn lower_word(s: &str) -> String {
    s.trim_start()
        .split(|c: char| !(c.is_alphabetic() || c == '\'' || c == '’'))
        .next()
        .unwrap_or("")
        .to_lowercase()
}

fn words(s: &str) -> usize {
    s.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Semi,
    Comma,
    Dash,
}

/// 引号和括号外面的 `;`、`, `、`—`：位置（字节）和切开处。
struct Event {
    mark: Mark,
    at: usize,
    /// 新一段从这里开始
    cut: usize,
}

fn events(s: &str) -> Vec<Event> {
    let mut out = Vec::new();
    let (mut depth, mut quoted) = (0i32, false);
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            '“' => quoted = true,
            '”' => quoted = false,
            '"' => quoted = !quoted,
            _ => {}
        }
        if depth > 0 || quoted {
            continue;
        }
        let end = i + c.len_utf8();
        match c {
            ';' => out.push(Event { mark: Mark::Semi, at: i, cut: end }),
            ',' if chars.peek().is_some_and(|(_, n)| n.is_whitespace()) => {
                out.push(Event { mark: Mark::Comma, at: i, cut: end });
            }
            '—' => out.push(Event { mark: Mark::Dash, at: i, cut: end }),
            _ => {}
        }
    }
    out
}

struct Cut {
    at: usize,
    level: u8,
    kind: Kind,
}

pub struct RuleSplitter;

impl RuleSplitter {
    fn cuts(s: &str, first: &mut (u8, Kind)) -> Vec<Cut> {
        let ev = events(s);
        let mut cuts: Vec<Cut> = Vec::new();
        if ev.is_empty() {
            return Self::no_comma(s).into_iter().collect();
        }
        let mut level = 0u8;
        let mut from = 0;
        let mut skip_until = 0;

        // 句首的从句：Because …, 主句
        if LEAD.contains(&lower_word(s).as_str())
            && let Some(c) = ev.iter().find(|e| e.mark == Mark::Comma)
            && words(&s[..c.at]) >= 4
            && words(&s[c.cut..]) >= 4
        {
            *first = (1, Kind::Clause);
            cuts.push(Cut { at: c.cut, level: 0, kind: Kind::Main });
            skip_until = c.cut;
            from = c.cut;
        }

        let dashes = ev.iter().filter(|e| e.mark == Mark::Dash).count();
        for (i, e) in ev.iter().enumerate() {
            if e.at < skip_until {
                continue;
            }
            match e.mark {
                Mark::Semi => {
                    if words(&s[from..e.at]) >= MIN_SEGMENT && words(&s[e.cut..]) >= MIN_SEGMENT {
                        cuts.push(Cut { at: e.cut, level: 0, kind: Kind::Coordinate });
                        level = 0;
                        from = e.cut;
                    }
                }
                Mark::Dash => {
                    // 只认成对的破折号，夹着至少 3 个词
                    let Some(close) = ev[i + 1..].iter().find(|x| x.mark == Mark::Dash) else {
                        continue;
                    };
                    if dashes == 2 && level == 0 && words(&s[e.cut..close.at]) >= 3 {
                        cuts.push(Cut { at: e.at, level: 1, kind: Kind::Aside });
                        cuts.push(Cut { at: close.cut, level: 0, kind: Kind::Main });
                        skip_until = close.cut;
                        from = close.cut;
                    }
                }
                Mark::Comma => {
                    if level != 0 {
                        continue;
                    }
                    let next = lower_word(&s[e.cut..]);
                    let before = &s[from..e.at];
                    let relative = RELATIVE.contains(&next.as_str());
                    if (relative || ADVERBIAL.contains(&next.as_str()))
                        && words(before) >= MIN_SEGMENT
                        && words(&s[e.cut..]) >= MIN_SEGMENT
                    {
                        cuts.push(Cut { at: e.cut, level: 1, kind: Kind::Clause });
                        level = 1;
                        from = e.cut;
                        if relative {
                            // which … , 后面接回主句：夹在中间的插入从句
                            let close = ev[i + 1..]
                                .iter()
                                .take_while(|x| x.mark != Mark::Semi)
                                .find(|x| x.mark == Mark::Comma)
                                .filter(|x| {
                                    let after = lower_word(&s[x.cut..]);
                                    words(&s[e.cut..x.at]) >= 4
                                        && words(&s[x.cut..]) >= 2
                                        && !["and", "or", "but", "nor", "yet", "so", ""]
                                            .contains(&after.as_str())
                                        && !RELATIVE.contains(&after.as_str())
                                        && !ADVERBIAL.contains(&after.as_str())
                                });
                            if let Some(x) = close {
                                cuts.push(Cut { at: x.cut, level: 0, kind: Kind::Main });
                                level = 0;
                                skip_until = x.cut;
                                from = x.cut;
                            }
                        }
                    } else if matches!(next.as_str(), "but" | "yet")
                        && words(before) >= MIN_SEGMENT
                        && words(&s[e.cut..]) >= MIN_SEGMENT
                    {
                        cuts.push(Cut { at: e.cut, level: 0, kind: Kind::Coordinate });
                        from = e.cut;
                    } else if matches!(next.as_str(), "and" | "or")
                        && words(before) >= 5
                        // 前面还有逗号多半是在列举
                        && !before.contains(',')
                        && words(&s[e.cut..]) >= 5
                    {
                        let rest = s[e.cut..].trim_start();
                        let after = lower_word(rest.split_once(char::is_whitespace).map_or("", |p| p.1));
                        if SUBJECT.contains(&after.as_str()) {
                            cuts.push(Cut { at: e.cut, level: 0, kind: Kind::Coordinate });
                            from = e.cut;
                        }
                    }
                }
            }
        }
        cuts
    }

    /// 整句没有逗号、分号、破折号时，只认句中的 because / although 等。
    fn no_comma(s: &str) -> Option<Cut> {
        if s.contains(['"', '“', '”', '(', ')']) {
            return None;
        }
        let mut at = 0;
        for w in s.split(' ') {
            let start = at;
            at += w.len() + 1;
            if start > 0
                && NO_COMMA.contains(&w.to_lowercase().as_str())
                && words(&s[..start]) >= 4
                && words(&s[start..]) >= 4
            {
                return Some(Cut { at: start, level: 1, kind: Kind::Clause });
            }
        }
        None
    }
}

impl SentenceSplitter for RuleSplitter {
    fn split(&self, s: &str) -> Vec<Segment> {
        if words(s) < MIN_WORDS {
            return whole(s);
        }
        let mut first = (0u8, Kind::Main);
        let cuts = Self::cuts(s, &mut first);
        if cuts.is_empty() {
            return whole(s);
        }
        let mut parts: Vec<(usize, usize, u8, Kind)> = Vec::new();
        let mut start = 0;
        let mut now = first;
        for c in &cuts {
            if c.at <= start || c.at >= s.len() {
                continue;
            }
            parts.push((start, c.at, now.0, now.1));
            start = c.at;
            now = (c.level, c.kind);
        }
        parts.push((start, s.len(), now.0, now.1));

        // 太短的一段并进前一段（第一段并进后一段）
        let mut merged: Vec<(usize, usize, u8, Kind)> = Vec::new();
        for p in parts {
            match merged.last_mut() {
                Some(last) if words(&s[p.0..p.1]) < MIN_SEGMENT => last.1 = p.1,
                _ => merged.push(p),
            }
        }
        if merged.len() > 1 && words(&s[merged[0].0..merged[0].1]) < MIN_SEGMENT {
            let second = merged.remove(1);
            merged[0].1 = second.1;
            merged[0].2 = second.2;
            merged[0].3 = second.3;
        }
        if merged.len() < 2 {
            return whole(s);
        }
        merged
            .into_iter()
            .map(|(a, b, level, kind)| Segment {
                text: s[a..b].to_string(),
                level,
                kind,
            })
            .collect()
    }
}
