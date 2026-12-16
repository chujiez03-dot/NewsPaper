//! 跳版和跨页拼接：按版号顺序，把续文接回原文。

use crate::columns::{ChunkKind, Part};
use crate::text::ends_sentence;
use std::collections::HashSet;

pub(crate) struct Story {
    pub parts: Vec<Part>,
    pub warnings: Vec<String>,
}

impl Story {
    fn turn_to(&self) -> Option<&str> {
        self.parts.last().unwrap().turn_to.as_deref()
    }

    fn last_line(&self) -> Option<&str> {
        let c = self.parts.iter().rev().flat_map(|p| p.chunks.iter().rev());
        c.filter(|c| c.kind == ChunkKind::Body)
            .find_map(|c| c.lines.last())
            .map(|l| l.text.as_str())
    }

    fn words(&self) -> HashSet<String> {
        words(self.parts.iter())
    }
}

fn words<'a>(parts: impl Iterator<Item = &'a Part>) -> HashSet<String> {
    parts
        .flat_map(|p| p.title.iter().chain(p.chunks.iter().flat_map(|c| &c.lines)))
        .flat_map(|l| l.text.split_whitespace())
        .filter(|w| w.len() >= 5 && w.starts_with(char::is_uppercase))
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase())
        .collect()
}

fn first_line(p: &Part) -> Option<&str> {
    p.chunks
        .iter()
        .find(|c| c.kind == ChunkKind::Body)
        .and_then(|c| c.lines.first())
        .map(|l| l.text.as_str())
}

/// 上文断在句中、下文小写开头。
fn continues(before: Option<&str>, after: Option<&str>) -> bool {
    match (before, after) {
        (Some(b), Some(a)) => !ends_sentence(b) && a.starts_with(char::is_lowercase),
        _ => false,
    }
}

fn score(story: &Story, part: &Part) -> usize {
    let shared = story
        .words()
        .intersection(&words(std::iter::once(part)))
        .count();
    let bonus = if continues(story.last_line(), first_line(part)) {
        4
    } else {
        0
    };
    shared + bonus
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
        let label = list[0].label.clone();
        let mut fresh = Vec::new();
        // 带 "Continued from" 的部分：和指向本版的原文两两打分，高分先配
        let (targets, rest): (Vec<Part>, Vec<Part>) = list
            .into_iter()
            .partition(|p| p.from.is_some() && !p.chunks.is_empty());
        let mut pairs: Vec<(usize, usize, usize)> = Vec::new();
        for (t, part) in targets.iter().enumerate() {
            for (s, story) in stories.iter().enumerate() {
                if story.turn_to() == Some(label.as_str()) {
                    pairs.push((score(story, part), s, t));
                }
            }
        }
        pairs.sort_by_key(|p| std::cmp::Reverse(p.0));
        let mut taken_story = HashSet::new();
        let mut owner = vec![None; targets.len()];
        for (_, s, t) in pairs {
            if owner[t].is_none() && taken_story.insert(s) {
                owner[t] = Some(s);
            }
        }
        for (t, part) in targets.into_iter().enumerate() {
            match owner[t] {
                Some(s) => stories[s].parts.push(part),
                None => fresh.push(Story {
                    parts: vec![part],
                    warnings: vec!["jump_unmatched".into()],
                }),
            }
        }
        for part in rest {
            if !part.title.is_empty() {
                fresh.push(Story {
                    parts: vec![part],
                    warnings: Vec::new(),
                });
                continue;
            }
            if part.chunks.is_empty() {
                continue;
            }
            // 无标题续文：先找指向本版的，再找断在句中的
            let first = first_line(&part);
            let near = |s: &Story| part.page - s.parts.last().unwrap().page <= 1;
            let found = stories
                .iter()
                .enumerate()
                .filter(|(i, s)| {
                    !taken_story.contains(i) && s.turn_to() == Some(part.label.as_str())
                })
                .max_by_key(|(_, s)| score(s, &part))
                .map(|(i, _)| i)
                // 本版只接了一篇续文时，剩下的无主段落也是它的
                .or_else(|| {
                    (taken_story.len() == 1)
                        .then(|| taken_story.iter().next().copied())
                        .flatten()
                })
                .or_else(|| {
                    stories
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(_, s)| near(s) && continues(s.last_line(), first))
                        .map(|(i, _)| i)
                })
                // 连续跨页的长文：整版续文没有任何标记时接着上一版
                .or_else(|| {
                    let size: usize = part.chunks.iter().map(|c| c.lines.len()).sum();
                    let long = |(_, s): &(usize, &Story)| {
                        s.parts.len() > 1 && part.page - s.parts.last().unwrap().page == 1
                    };
                    (size >= 60)
                        .then(|| stories.iter().enumerate().find(long))
                        .flatten()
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
