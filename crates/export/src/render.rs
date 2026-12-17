//! 把一篇文章、一期的标注排成 Markdown。不含整篇原文，只有摘录、笔记、颜色、标签和出处。

use crate::text::{
    clean, escape_inline, link_target, note_body, quote_block, tag_name, yaml_str,
};
use duibao_contracts::annotation::{Annotation, Source, Target};
use duibao_library::VocabItem;
use std::collections::BTreeMap;

/// 报名对照：只认 WSJ，其他原样用。
pub fn paper_label(paper: &str) -> &str {
    let p = paper.trim();
    if p.eq_ignore_ascii_case("The Wall Street Journal") || p.eq_ignore_ascii_case("Wall Street Journal") {
        "华尔街日报"
    } else {
        p
    }
}

pub struct ArticleDoc {
    pub id: String,
    pub paper: String,
    pub date: String,
    pub slug: String,
    pub issue: Option<String>,
    pub page: Option<String>,
    pub section: Option<String>,
    pub title: String,
    pub authors: Vec<String>,
    /// 已经清洗成 Obsidian 标签、去重、排序
    pub tags: Vec<String>,
    /// 划线，按文中顺序
    pub marks: Vec<Annotation>,
    /// 整篇笔记
    pub notes: Vec<Annotation>,
}

pub struct IssueEntry {
    pub page: String,
    pub title: String,
    /// 文件当前的名字（读者改过名就是新名字），不含 `.md`
    pub stem: String,
    pub count: usize,
}

pub struct IssueDoc {
    pub id: String,
    pub paper: String,
    pub date: String,
    pub issue: Option<String>,
    pub tags: Vec<String>,
    pub entries: Vec<IssueEntry>,
    /// 整期笔记
    pub notes: Vec<Annotation>,
    /// 归不到任何文章的标注
    pub others: Vec<Annotation>,
}

pub fn clean_tags<'a>(tags: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = tag_name(t);
        if !t.is_empty() && !out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            out.push(t);
        }
    }
    out.sort_by_key(|t| t.to_lowercase());
    out
}

fn link_name(stem: &str) -> String {
    stem.chars()
        .map(|c| if "[]|#^".contains(c) { ' ' } else { c })
        .collect()
}

fn day(a: &Annotation) -> &str {
    a.created_at.get(..10).unwrap_or(&a.created_at)
}

fn para_no(pid: &str) -> String {
    let n = pid.strip_prefix('p').unwrap_or(pid);
    n.to_string()
}

fn place(a: &Annotation) -> Option<String> {
    let Target::Range { start, end, .. } = &a.target else {
        return None;
    };
    let (s, e) = (para_no(&start.paragraph_id), para_no(&end.paragraph_id));
    Some(if s == e {
        format!("第 {s} 段")
    } else {
        format!("第 {s}–{e} 段")
    })
}

fn source_link(a: &Annotation) -> Option<String> {
    (!a.permalink.is_empty()).then(|| format!("[原文]({})", link_target(&a.permalink)))
}

/// 一条标注：摘录、笔记、一行元信息。
pub fn item(a: &Annotation, callout: bool) -> String {
    let mut out = String::new();
    let mut meta: Vec<String> = Vec::new();
    match &a.target {
        Target::Range { quote, anchored, .. } => {
            let mut tail = format!("— {}", place(a).unwrap_or_default());
            if let Some(link) = source_link(a) {
                tail.push_str(" · ");
                tail.push_str(&link);
            }
            out.push_str(&if callout {
                callout_block(a, quote, &tail)
            } else {
                quote_block(quote, &tail)
            });
            out.push('\n');
            if let Some(color) = &a.color {
                meta.push(format!("颜色：{}", escape_inline(color.name.trim())));
            }
            if !anchored {
                meta.push("⚠ 原文位置已失效".into());
            }
        }
        _ => {
            if let Some(link) = source_link(a) {
                meta.push(link);
            }
        }
    }
    let note_inside = callout && matches!(a.target, Target::Range { .. });
    if !note_inside
        && let Some(note) = a.note_markdown.as_deref().map(note_body)
        && !note.is_empty()
    {
        out.push_str(&note);
        out.push_str("\n\n");
    }
    let tags = clean_tags(a.tags.iter().map(String::as_str));
    if !tags.is_empty() {
        let list: Vec<String> = tags.iter().map(|t| format!("#{t}")).collect();
        meta.push(format!("标签：{}", list.join(" ")));
    }
    meta.push(day(a).to_string());
    out.push_str(&meta.join(" · "));
    out.push_str("\n\n");
    out
}

/// 只有笔记没有内容也没有标签的整篇笔记不输出。
fn has_content(a: &Annotation) -> bool {
    a.note_markdown.as_deref().is_some_and(|n| !n.trim().is_empty()) || !a.tags.is_empty()
}

fn notes_section(heading: &str, notes: &[Annotation]) -> String {
    let shown: Vec<&Annotation> = notes.iter().filter(|a| has_content(a)).collect();
    if shown.is_empty() {
        return String::new();
    }
    let mut out = format!("## {heading}\n\n");
    for a in shown {
        out.push_str(&item(a, false));
    }
    out
}

pub fn article_block(doc: &ArticleDoc, index_stem: &str, callout: bool) -> String {
    let mut out = format!("# {}\n\n", escape_inline(clean(&doc.title).trim()));
    let mut line = vec![format!("[[{}]]", link_name(index_stem))];
    if let Some(p) = &doc.page {
        line.push(escape_inline(p));
    }
    if !doc.authors.is_empty() {
        line.push(escape_inline(&doc.authors.join(", ")));
    }
    out.push_str(&line.join(" · "));
    out.push_str("\n\n");

    let mut groups: BTreeMap<i64, (String, Vec<&Annotation>)> = BTreeMap::new();
    for a in &doc.marks {
        let (id, name) = match &a.color {
            Some(c) if !c.name.trim().is_empty() => (c.id, c.name.trim().to_string()),
            Some(c) => (c.id, "未命名颜色".into()),
            None => (i64::MAX, "无颜色".into()),
        };
        groups.entry(id).or_insert_with(|| (name, Vec::new())).1.push(a);
    }
    for (name, items) in groups.values() {
        out.push_str(&format!("## {}（{}）\n\n", escape_inline(name), items.len()));
        for a in items {
            out.push_str(&item(a, callout));
        }
    }
    out.push_str(&notes_section("整篇笔记", &doc.notes));
    if doc.marks.is_empty() && !doc.notes.iter().any(has_content) {
        out.push_str("（这篇文章目前没有标注。）\n\n");
    }
    out
}

/// 标注全部删除后：区块只留标题。
pub fn empty_article_block(title: &str) -> String {
    format!(
        "# {}\n\n（这篇文章目前没有标注。）\n\n",
        escape_inline(clean(title).trim())
    )
}

pub fn empty_issue_block(title: &str) -> String {
    format!(
        "# {}\n\n（本期目前没有标注。）\n\n",
        escape_inline(clean(title).trim())
    )
}

fn page_key(label: &str) -> (String, u32, String) {
    let letters: String = label.chars().take_while(|c| c.is_alphabetic()).collect();
    let digits: String = label
        .chars()
        .skip(letters.chars().count())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    (letters, digits.parse().unwrap_or(0), label.to_string())
}

pub fn issue_block(doc: &IssueDoc, callout: bool) -> String {
    let mut out = format!(
        "# {} {}\n\n",
        doc.date,
        escape_inline(paper_label(&doc.paper))
    );
    out.push_str(&notes_section("整期笔记", &doc.notes));
    out.push_str(&format!("## 文章（{}）\n\n", doc.entries.len()));
    let mut entries: Vec<&IssueEntry> = doc.entries.iter().collect();
    entries.sort_by_key(|e| (page_key(&e.page), e.title.to_lowercase()));
    for e in entries {
        out.push_str(&format!(
            "- [[{}]] · {} 条标注\n",
            link_name(&e.stem),
            e.count
        ));
    }
    out.push('\n');
    if !doc.others.is_empty() {
        out.push_str("## 其他标注\n\n");
        for a in &doc.others {
            out.push_str(&item(a, callout));
        }
    }
    out
}

/// 文章 frontmatter 里程序管理的键，`(键, 整行)`。分成标签之前和之后两段。
pub type Lines = Vec<(&'static str, String)>;

pub fn article_front(doc: &ArticleDoc) -> (Lines, Lines) {
    let mut head: Vec<(&'static str, String)> = vec![
        ("duibao_id", format!("duibao_id: {}", yaml_str(&doc.id))),
        ("type", "type: wsj-article".into()),
        ("paper", format!("paper: {}", yaml_str(&doc.paper))),
        ("date", format!("date: {}", yaml_str(&doc.date))),
    ];
    if let Some(i) = &doc.issue {
        head.push(("issue", format!("issue: {}", yaml_str(i))));
    }
    if let Some(p) = &doc.page {
        head.push(("page", format!("page: {}", yaml_str(p))));
    }
    if let Some(s) = &doc.section {
        head.push(("section", format!("section: {}", yaml_str(s))));
    }
    head.push(("title", format!("title: {}", yaml_str(&doc.title))));
    if !doc.authors.is_empty() {
        let authors: Vec<String> = doc.authors.iter().map(|a| yaml_str(a)).collect();
        head.push(("author", format!("author: [{}]", authors.join(", "))));
    }
    head.push(("highlights", format!("highlights: {}", doc.marks.len())));
    let tail = vec![(
        "source",
        format!("source: {}", yaml_str(&format!("duibao://{}/{}", doc.date, doc.slug))),
    )];
    (head, tail)
}

pub fn issue_front(doc: &IssueDoc) -> (Lines, Lines) {
    let marks: usize = doc.entries.iter().map(|e| e.count).sum();
    let mut head: Vec<(&'static str, String)> = vec![
        ("duibao_id", format!("duibao_id: {}", yaml_str(&doc.id))),
        ("type", "type: wsj-issue".into()),
        ("paper", format!("paper: {}", yaml_str(&doc.paper))),
        ("date", format!("date: {}", yaml_str(&doc.date))),
    ];
    if let Some(i) = &doc.issue {
        head.push(("issue", format!("issue: {}", yaml_str(i))));
    }
    head.push(("articles", format!("articles: {}", doc.entries.len())));
    head.push(("highlights", format!("highlights: {marks}")));
    let tail = vec![("source", format!("source: {}", yaml_str(&format!("duibao://{}", doc.date))))];
    (head, tail)
}


/// 表格单元格：多行合并成一行（用 `<br>`），`|` 等特殊字符转义。
fn cell(text: &str) -> String {
    clean(text)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(escape_inline)
        .collect::<Vec<_>>()
        .join("<br>")
}

/// 出处的永久链接：整篇文章（契约里没有只到段落的写法）。
fn article_link(source: &Source) -> Option<String> {
    let slug = source.article_slug.as_deref()?;
    Some(format!("duibao://{}/{}", source.date, slug))
}

fn source_label(source: &Source) -> String {
    let mut parts = vec![paper_label(&source.paper).to_string(), source.date.clone()];
    if let Some(p) = &source.page_label {
        parts.push(p.clone());
    }
    if let Some(t) = &source.title {
        parts.push(t.clone());
    }
    parts.join(" ")
}

/// 生词本表格的一行。
pub fn vocab_row(item: &VocabItem) -> String {
    let w = &item.word;
    let mut word = cell(&w.lemma);
    let mut sentence = String::new();
    let mut origin = String::new();
    if let Some(c) = &item.context {
        if !c.surface.is_empty() && !c.surface.eq_ignore_ascii_case(&w.lemma) {
            word.push_str(&format!("（{}）", cell(&c.surface)));
        }
        sentence = cell(&c.sentence);
        let label = cell(&source_label(&c.source));
        origin = match article_link(&c.source) {
            Some(url) => format!("[{label}]({})", link_target(&url)),
            None => label,
        };
    }
    let added = w.created_at.get(..10).unwrap_or(&w.created_at);
    format!(
        "| {word} | {} | {sentence} | {origin} | {added} |\n",
        cell(w.meaning.as_deref().unwrap_or(""))
    )
}

pub fn vocab_block(count: usize, rows: &str) -> String {
    format!(
        "# 生词本\n\n共 {count} 个词。\n\n| 单词 | 词义 | 例句 | 出处 | 加入日期 |\n|---|---|---|---|---|\n{rows}\n"
    )
}

pub fn empty_vocab_block() -> String {
    "# 生词本\n\n（生词本里目前没有词。）\n\n".to_string()
}

/// 汇总里一条标注属于哪篇文章：用来分组。
pub fn group_key(a: &Annotation) -> String {
    format!(
        "{}/{}/{}",
        a.source.paper,
        a.source.date,
        a.source.article_slug.as_deref().unwrap_or("")
    )
}

pub fn group_header(a: &Annotation) -> String {
    match &a.source.article_slug {
        None => "## 其他\n\n".to_string(),
        Some(_) => {
            let mut line = vec![
                escape_inline(paper_label(&a.source.paper)),
                a.source.date.clone(),
            ];
            if let Some(p) = &a.source.page_label {
                line.push(escape_inline(p));
            }
            if let Some(url) = article_link(&a.source) {
                line.push(format!("[原文]({})", link_target(&url)));
            }
            format!(
                "## {}\n\n{}\n\n",
                escape_inline(a.source.title.as_deref().unwrap_or("（无标题）")),
                line.join(" · ")
            )
        }
    }
}

pub fn summary_block(title: &str, filter: &str, total: usize, groups: &str) -> String {
    let mut out = format!("# {}\n\n", escape_inline(clean(title).trim()));
    if !filter.is_empty() {
        out.push_str(&format!("筛选：{filter}\n\n"));
    }
    out.push_str(&format!("共 {total} 条标注。\n\n{groups}"));
    out
}

pub fn empty_summary_block(title: &str) -> String {
    format!("# {}\n\n（目前没有符合条件的标注。）\n\n", escape_inline(clean(title).trim()))
}

pub fn escape_inline_pub(s: &str) -> String {
    escape_inline(s)
}

/// Obsidian Callout 的类型：按默认颜色名对应，其他名字用 `note`。
pub fn callout_type(color_name: &str) -> &'static str {
    match color_name.trim() {
        "引文" => "quote",
        "重点" => "important",
        "例子" => "example",
        "疑问" => "question",
        "数据" => "abstract",
        _ => "note",
    }
}

/// 划线做成 Callout：摘录、出处行和笔记都在里面，颜色名当标题。
fn callout_block(a: &Annotation, quote: &str, tail: &str) -> String {
    let name = a.color.as_ref().map(|c| c.name.trim()).unwrap_or("");
    let ty = callout_type(name);
    let title = clean(name).replace('\n', " ");
    let mut out = if title.is_empty() {
        format!("> [!{ty}]\n")
    } else {
        format!("> [!{ty}] {}\n", escape_inline(&title))
    };
    out.push_str(&quote_block(quote, tail));
    if let Some(note) = a.note_markdown.as_deref().map(note_body)
        && !note.is_empty()
    {
        out.push_str(">\n");
        for line in note.lines() {
            if line.trim().is_empty() {
                out.push_str(">\n");
            } else {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}
