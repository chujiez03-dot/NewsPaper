//! 跳版和跨页拼接：按版号顺序，把续文接回原文。

use crate::columns::{ChunkKind, Part};
use crate::lines::Line;
use crate::text::ends_sentence;
use std::collections::HashSet;

pub(crate) struct Story {
    pub parts: Vec<Part>,
    pub warnings: Vec<String>,
}

impl Story {
    fn turn_to(&self) -> Option<&str> {
        // 同版补接的无主栏不能遮住这版的跳转行。
        let last = self.parts.last()?.page;
        self.parts
            .iter()
            .rev()
            .take_while(|p| p.page == last)
            .find_map(|p| p.turn_to.as_deref())
    }

    fn last_line(&self) -> Option<&str> {
        let c = self.parts.iter().rev().flat_map(|p| p.chunks.iter().rev());
        c.filter(|c| c.kind == ChunkKind::Body)
            .find_map(|c| c.lines.last())
            .map(|l| l.text.as_str())
    }
}

fn words<'a>(lines: impl Iterator<Item = &'a Line>) -> HashSet<String> {
    lines
        .flat_map(|l| l.text.split_whitespace())
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()))
        .filter(|w| w.len() >= 5 && w.starts_with(char::is_uppercase))
        .map(str::to_lowercase)
        .collect()
}

fn body(p: &Part) -> impl Iterator<Item = &Line> {
    p.chunks
        .iter()
        .filter(|c| c.kind == ChunkKind::Body)
        .flat_map(|c| &c.lines)
}

fn first_line(p: &Part) -> Option<&str> {
    p.chunks
        .iter()
        .find(|c| c.kind == ChunkKind::Body)
        .and_then(|c| c.lines.first())
        .map(|l| l.text.as_str())
}

/// 上文断在句中。引语后的逗号可能在闭引号内，下文也可能以带点的首字母缩写起头。
fn continues(before: Option<&str>, after: Option<&str>) -> bool {
    let Some((before, after)) = before.zip(after) else {
        return false;
    };
    if ends_sentence(before)
        && !before
            .trim_end_matches(['”', '’', '"', '\''])
            .ends_with(',')
    {
        return false;
    }
    let first = after.split_whitespace().next().unwrap_or("");
    after.starts_with(char::is_lowercase)
        || (first.matches('.').count() >= 2
            && first
                .split_terminator('.')
                .all(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_uppercase()))
}

/// 两边写明的版号都必须相符。单边标记还需要句子衔接，标题只在其他证据相同时破局。
fn rank(story: &Story, part: &Part) -> Option<(bool, bool, usize, usize)> {
    let source = story.parts.last()?;
    let to = story.turn_to().filter(|s| !s.is_empty());
    let from = part.from.as_deref().filter(|s| !s.is_empty());
    if to.is_some_and(|t| t != part.label)
        || from.is_some_and(|f| f != source.label)
        || (to.is_none() && from.is_none())
    {
        return None;
    }
    let both = to.is_some() && from.is_some();
    let flows = continues(story.last_line(), first_line(part));
    if !both && !flows {
        return None;
    }
    let shared = words(story.parts.iter().flat_map(body))
        .intersection(&words(body(part)))
        .count();
    let title = words(source.title.iter())
        .intersection(&words(part.title.iter()))
        .count();
    Some((both, flows, shared, title))
}

/// `parts` 要按版面顺序给进来。接不上原文的无标题续文丢掉（体现在 Stats 里）。
pub(crate) fn stitch(parts: Vec<Part>) -> Vec<Story> {
    let mut stories: Vec<Story> = Vec::new();
    let mut pages: Vec<Vec<Part>> = Vec::new();
    for p in parts {
        match pages.last_mut() {
            Some(list) if list[0].page == p.page => list.push(p),
            _ => pages.push(vec![p]),
        }
    }
    for list in pages {
        let mut fresh = Vec::new();
        // 所有候选先统一配对，避免缺标记的一方抢走双向都明确的配对。
        let mut pairs = Vec::new();
        for (t, part) in list.iter().enumerate() {
            for (s, story) in stories.iter().enumerate() {
                if let Some(key) = rank(story, part) {
                    pairs.push((key, s, t));
                }
            }
        }
        pairs.sort_by_key(|p| std::cmp::Reverse(p.0));
        let mut taken_story = HashSet::new();
        let mut owner = vec![None; list.len()];
        for (_, s, t) in pairs {
            if owner[t].is_none() && taken_story.insert(s) {
                owner[t] = Some(s);
            }
        }
        let mut orphans = Vec::new();
        for (part, matched) in list.into_iter().zip(owner) {
            if let Some(s) = matched {
                stories[s].parts.push(part);
            } else if part.from.is_some() || !part.title.is_empty() {
                let mut warnings = Vec::new();
                if part.from.is_some() {
                    warnings.push("jump_unmatched".into());
                }
                fresh.push(Story {
                    parts: vec![part],
                    warnings,
                });
            } else {
                orphans.push(part);
            }
        }
        for part in orphans {
            // 同版剩下的无主栏优先归给本版唯一接上的文章。
            let first = first_line(&part);
            let near = |s: &Story| part.page == s.parts.last().unwrap().page + 1;
            let found = (taken_story.len() == 1)
                .then(|| taken_story.iter().next().copied())
                .flatten()
                .or_else(|| {
                    stories
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(_, s)| {
                            near(s) && s.turn_to().is_none() && continues(s.last_line(), first)
                        })
                        .map(|(i, _)| i)
                })
                // 连续多版的无标题长文可能恰好在完整句处换版。仅剩去向标记时，
                // 须同时看到上文收句、下版以新小节起头，不能仅凭篇幅接上。
                .or_else(|| {
                    let size: usize = part.chunks.iter().map(|c| c.lines.len()).sum();
                    if size < 60 {
                        return None;
                    }
                    let new_section = part.chunks[0].kind == ChunkKind::Subhead
                        && first.is_some_and(|t| t.starts_with(char::is_uppercase));
                    stories
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| near(s))
                        .filter(|(_, s)| match s.turn_to() {
                            Some(to) => {
                                to == part.label
                                    && new_section
                                    && s.last_line().is_some_and(ends_sentence)
                            }
                            None => s.parts.len() > 1,
                        })
                        .max_by_key(|(_, s)| s.turn_to().is_some())
                        .map(|(i, _)| i)
                });
            if let Some(i) = found {
                stories[i].parts.push(part);
            }
        }
        stories.append(&mut fresh);
    }
    for s in &mut stories {
        if s.turn_to().is_some() {
            s.warnings.push("jump_unmatched".into());
        }
    }
    stories
}
