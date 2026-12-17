//! frontmatter：只认顶层的 `键: 值`，不认识的键原样保留（包括多行的值）。

use crate::text::yaml_list;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Front {
    /// 每项是一个键和它占的所有行；第一行以 `键:` 开头
    entries: Vec<(String, Vec<String>)>,
}

fn key_of(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(':')?;
    let ok = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    ok.then_some(key)
}

impl Front {
    /// `lines` 是两条 `---` 之间的内容。
    pub fn parse(lines: &str) -> Front {
        let mut entries: Vec<(String, Vec<String>)> = Vec::new();
        for line in lines.lines() {
            match key_of(line) {
                Some(key) => entries.push((key.to_string(), vec![line.to_string()])),
                None => match entries.last_mut() {
                    Some((_, body)) => body.push(line.to_string()),
                    None => entries.push((String::new(), vec![line.to_string()])),
                },
            }
        }
        Front { entries }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        for (_, lines) in &self.entries {
            for l in lines {
                out.push_str(l);
                out.push('\n');
            }
        }
        out
    }

    fn find(&self, key: &str) -> Option<&Vec<String>> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, l)| l)
    }

    fn rest(&self, key: &str) -> Option<String> {
        let first = self.find(key)?.first()?;
        Some(first[key.len() + 1..].trim().to_string())
    }

    pub fn scalar(&self, key: &str) -> Option<String> {
        let rest = self.rest(key)?;
        (!rest.is_empty()).then(|| unquote(&rest))
    }

    /// 流式 `[a, b]` 和块式 `- a` 两种写法都认。
    pub fn list(&self, key: &str) -> Option<Vec<String>> {
        let lines = self.find(key)?;
        let rest = lines[0][key.len() + 1..].trim();
        if let Some(inner) = rest.strip_prefix('[') {
            return Some(split_flow(inner.trim_end().trim_end_matches(']')));
        }
        if !rest.is_empty() {
            return Some(vec![unquote(rest)]);
        }
        Some(
            lines[1..]
                .iter()
                .filter_map(|l| l.trim_start().strip_prefix('-'))
                .map(|v| unquote(v.trim()))
                .filter(|v| !v.is_empty())
                .collect(),
        )
    }

    /// 已有的键原地替换，没有的加在最后。
    pub fn set(&mut self, key: &str, line: String) {
        let lines = vec![line];
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some((_, old)) => *old = lines,
            None => self.entries.push((key.to_string(), lines)),
        }
    }
}

fn unquote(raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        let mut out = String::new();
        let mut chars = raw[1..raw.len() - 1].chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(o) => out.push(o),
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    } else if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        raw[1..raw.len() - 1].replace("''", "'")
    } else {
        raw.to_string()
    }
}

fn split_flow(inner: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in inner.chars() {
        match quote {
            Some(q) => {
                cur.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' && q == '"' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
            }
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                cur.push(c);
            }
            None if c == ',' => items.push(std::mem::take(&mut cur)),
            None => cur.push(c),
        }
    }
    items.push(cur);
    items
        .into_iter()
        .map(|i| unquote(i.trim()))
        .filter(|i| !i.is_empty())
        .collect()
}

/// 读者手加的标签一律保留；只删掉「上次程序写入、现在 app 里已没有」的，再补上新增的。
pub fn merge_tags(in_file: &[String], written_before: &[String], now: &[String]) -> Vec<String> {
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let mut out: Vec<String> = in_file
        .iter()
        .filter(|t| {
            let was_ours = written_before.iter().any(|w| same(w, t));
            let still = now.iter().any(|n| same(n, t));
            !was_ours || still
        })
        .cloned()
        .collect();
    for tag in now {
        if !out.iter().any(|t| same(t, tag)) {
            out.push(tag.clone());
        }
    }
    out
}

/// 把程序管理的键合并进已有的 frontmatter。`head`、`tail` 是按固定顺序排好的 `(键, 整行)`，
/// `tags` 和 `duibao_tags` 夹在两者之间，按合并规则写。已有的键原地替换，新键依次加在最后。
pub fn apply(
    existing: Option<&str>,
    head: &[(&str, String)],
    tags: Option<&[String]>,
    tail: &[(&str, String)],
) -> String {
    let mut front = existing.map(Front::parse).unwrap_or_default();
    let in_file = front.list("tags");
    let before = front.list("duibao_tags").unwrap_or_default();
    for (key, line) in head {
        front.set(key, line.clone());
    }
    if let Some(now) = tags {
        let merged = merge_tags(in_file.as_deref().unwrap_or(&[]), &before, now);
        // 合并结果和文件里一样时保持原样（不把读者的块式写法改成流式）
        if in_file.as_deref() != Some(merged.as_slice()) {
            front.set("tags", format!("tags: {}", yaml_list(&merged)));
        }
        front.set("duibao_tags", format!("duibao_tags: {}", yaml_list(now)));
    }
    for (key, line) in tail {
        front.set(key, line.clone());
    }
    front.render()
}
#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_scalars_lists_and_multiline_values() {
        let f = Front::parse(
            "title: \"A \\\"q\\\"\"\nnote: 'it''s'\ntags:\n  - a\n  - \"b c\"\nflow: [x, \"y, z\"]\ncustom: keep\n  more\n",
        );
        assert_eq!(f.scalar("title").unwrap(), "A \"q\"");
        assert_eq!(f.scalar("note").unwrap(), "it's");
        assert_eq!(f.list("tags").unwrap(), s(&["a", "b c"]));
        assert_eq!(f.list("flow").unwrap(), s(&["x", "y, z"]));
        assert!(f.render().contains("custom: keep\n  more\n"));
    }

    #[test]
    fn unknown_keys_and_order_survive() {
        let out = apply(
            Some("zzz: 1\ntitle: old\nmine: |\n  text\n"),
            &[("title", "title: \"new\"".into())],
            None,
            &[],
        );
        assert_eq!(out, "zzz: 1\ntitle: \"new\"\nmine: |\n  text\n");
    }

    #[test]
    fn merge_keeps_readers_tags_drops_only_ours_that_are_gone() {
        let merged = merge_tags(
            &s(&["AI", "mine", "old", "Shared"]),
            &s(&["AI", "old", "shared"]),
            &s(&["AI", "new", "shared"]),
        );
        assert_eq!(merged, s(&["AI", "mine", "Shared", "new"]));
    }

    #[test]
    fn merge_does_not_drop_a_tag_the_reader_added_before_we_wrote_it() {
        // 读者先手加了 old，程序从没写过它：就算 app 里没有，也保留
        assert_eq!(merge_tags(&s(&["old"]), &[], &[]), s(&["old"]));
    }

    #[test]
    fn apply_writes_tags_and_remembers_them() {
        let out = apply(None, &[("title", "title: \"t\"".into())], Some(&s(&["AI", "中美"])), &[]);
        let f = Front::parse(&out);
        assert_eq!(f.list("tags").unwrap(), s(&["AI", "中美"]));
        assert_eq!(f.list("duibao_tags").unwrap(), s(&["AI", "中美"]));
        let again = apply(Some(&out), &[("title", "title: \"t\"".into())], Some(&s(&["AI", "中美"])), &[]);
        assert_eq!(again, out);
    }

    #[test]
    fn block_style_tags_are_not_rewritten_when_unchanged() {
        let old = "tags:\n  - AI\nduibao_tags: [AI]\n";
        let out = apply(Some(old), &[], Some(&s(&["AI"])), &[]);
        assert_eq!(out, old);
    }
}
