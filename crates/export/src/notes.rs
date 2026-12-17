//! 导出流程：逐期、逐篇读标注，写进用户选的文件夹。

use crate::compose::{Plan, compose};
use crate::front::Front;
use crate::fsname::{MAX_STEM, numbered, sanitize};
use crate::io::{Replace, Scan, read_existing, replace, scan};
use crate::render::{
    ArticleDoc, IssueDoc, IssueEntry, article_block, article_front, clean_tags, empty_article_block,
    empty_issue_block, empty_summary_block, empty_vocab_block, issue_block, issue_front, paper_label,
};
use duibao_contracts::annotation::{Annotation, Target};
use duibao_library::{AnnotationQuery, Library};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("请先在设置里选择导出文件夹")]
    NoFolder,
    #[error("导出文件夹不存在，或不是文件夹：{0}")]
    BadFolder(String),
    #[error("读取资料库出错：{0}")]
    Library(#[from] duibao_library::Error),
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Skipped {
    /// 相对导出文件夹，用 `/`
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Report {
    pub created: u32,
    pub updated: u32,
    pub unchanged: u32,
    /// 标注都删光了，区块改成「没有标注」的文件数
    pub emptied: u32,
    /// 写进文件的标注条数
    pub annotations: u32,
    /// 写进生词本.md 的词数
    pub words: u32,
    /// 写了文件的主题本数
    pub collections: u32,
    pub skipped: Vec<Skipped>,
}

/// 导出选项。默认值都是「关」，和没有这个选项时的输出完全一样。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// 用 Obsidian 的 Callout 语法（`> [!quote]`）显示划线，按颜色区分
    pub callout: bool,
}

const PAGE: u32 = 200;
/// Windows 路径上限 260，留一点余量。
const PATH_BUDGET: usize = 240;

/// 导出到 `folder`：文章笔记、本期索引、生词本、主题本。`now` 是 RFC 3339 UTC 时间，写进 `updated`。
/// 没有设置文件夹时什么都不写。选项全用默认值（都是关）。
pub fn export_notes(lib: &Library, folder: Option<&Path>, now: &str) -> Result<Report, Error> {
    export_notes_opts(lib, folder, now, Options::default())
}

/// 同上，带选项。
pub fn export_notes_opts(
    lib: &Library,
    folder: Option<&Path>,
    now: &str,
    opts: Options,
) -> Result<Report, Error> {
    export_all(lib, folder, now, opts, &|_| {})
}

fn start<'a>(
    folder: Option<&'a Path>,
    now: &'a str,
    hook: &'a dyn Fn(&Path),
    opts: Options,
) -> Result<Run<'a>, Error> {
    let root = match folder {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => return Err(Error::NoFolder),
    };
    if !root.is_dir() {
        return Err(Error::BadFolder(root.display().to_string()));
    }
    Ok(Run {
        root,
        now,
        scan: scan(root),
        seen: HashSet::new(),
        claimed: HashSet::new(),
        report: Report::default(),
        hook,
        opts,
    })
}

/// 同上；`before_replace` 在每次替换文件前调用，测试用来模拟读者同时在改文件。
#[doc(hidden)]
pub fn export_notes_with(
    lib: &Library,
    folder: Option<&Path>,
    now: &str,
    before_replace: &dyn Fn(&Path),
) -> Result<Report, Error> {
    export_all(lib, folder, now, Options::default(), before_replace)
}

fn export_all(
    lib: &Library,
    folder: Option<&Path>,
    now: &str,
    opts: Options,
    before_replace: &dyn Fn(&Path),
) -> Result<Report, Error> {
    let mut run = start(folder, now, before_replace, opts)?;
    run.all(lib)?;
    run.vocab(lib)?;
    run.collections(lib)?;
    // 只有完整导出才清空「这次没有内容可写」的旧文件
    run.empty_the_rest();
    Ok(run.report)
}

/// 把一个筛选结果导出成一篇汇总（`标注汇总/<名字>.md`），按文章分组，每条带出处。
/// 同名汇总再次导出时更新同一个文件。其他文件不动。
pub fn export_summary(
    lib: &Library,
    folder: Option<&Path>,
    name: &str,
    query: &AnnotationQuery,
    now: &str,
) -> Result<Report, Error> {
    export_summary_opts(lib, folder, name, query, now, Options::default())
}

/// 同上，带选项。
pub fn export_summary_opts(
    lib: &Library,
    folder: Option<&Path>,
    name: &str,
    query: &AnnotationQuery,
    now: &str,
    opts: Options,
) -> Result<Report, Error> {
    let mut run = start(folder, now, &|_| {}, opts)?;
    let id = format!("summary/{}", name.trim());
    run.summary(lib, &id, "标注汇总", name.trim(), query)?;
    Ok(run.report)
}

pub(crate) struct Run<'a> {
    pub(crate) root: &'a Path,
    pub(crate) now: &'a str,
    pub(crate) scan: Scan,
    /// 这次导出处理过的 duibao_id
    pub(crate) seen: HashSet<String>,
    /// 这次已经分配出去的新路径（小写），避免两篇撞名
    pub(crate) claimed: HashSet<String>,
    pub(crate) report: Report,
    pub(crate) hook: &'a dyn Fn(&Path),
    pub(crate) opts: Options,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Normal,
    Emptied,
}

pub(crate) fn all_rows(lib: &Library, q: &AnnotationQuery) -> Result<Vec<duibao_library::AnnotationRow>, Error> {
    let mut rows = Vec::new();
    loop {
        let page = lib.annotation_page(&AnnotationQuery {
            offset: rows.len() as u32,
            limit: PAGE,
            ..q.clone()
        })?;
        let got = page.items.len();
        rows.extend(page.items);
        if got == 0 || rows.len() as u32 >= page.total {
            return Ok(rows);
        }
    }
}

fn pid_no(pid: &str) -> u32 {
    pid.strip_prefix('p').unwrap_or(pid).parse().unwrap_or(0)
}

fn order_key(a: &Annotation) -> (u32, u32, String, String) {
    match &a.target {
        Target::Range { start, .. } => (
            pid_no(&start.paragraph_id),
            start.offset,
            a.created_at.clone(),
            a.id.clone(),
        ),
        _ => (0, 0, a.created_at.clone(), a.id.clone()),
    }
}

fn issue_label(source: &duibao_contracts::annotation::Source) -> Option<String> {
    match (source.volume.as_deref(), source.number.as_deref()) {
        (Some(v), Some(n)) => Some(format!("Vol. {v} No. {n}")),
        (Some(v), None) => Some(format!("Vol. {v}")),
        (None, Some(n)) => Some(format!("No. {n}")),
        (None, None) => None,
    }
}

impl Run<'_> {
    fn rel(&self, path: &Path) -> String {
        path.strip_prefix(self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn skip(&mut self, path: &Path, reason: impl Into<String>) {
        let path = self.rel(path);
        self.report.skipped.push(Skipped {
            path,
            reason: reason.into(),
        });
    }

    /// 这个 id 现在的文件：读者移动、改名过的以现在的为准；没有就在 `dir` 下起一个没被占用的新名字。
    pub(crate) fn path_for(&mut self, id: &str, dir: Option<&str>, stem: &str) -> PathBuf {
        if let Some(found) = self.scan.files.get(id) {
            return found.path.clone();
        }
        let base = match dir {
            Some(d) => self.root.join(d),
            None => self.root.to_path_buf(),
        };
        let used = self.root.to_string_lossy().chars().count() + dir.map_or(0, |d| d.chars().count() + 1);
        let max = PATH_BUDGET.saturating_sub(used + 12).clamp(20, MAX_STEM);
        let stem = sanitize(stem, max);
        for n in 1.. {
            let candidate = base.join(format!("{}.md", numbered(&stem, n)));
            let key = candidate.to_string_lossy().to_lowercase();
            if !candidate.exists() && !self.claimed.contains(&key) {
                self.claimed.insert(key);
                return candidate;
            }
        }
        unreachable!()
    }

    pub(crate) fn write(&mut self, id: &str, path: &Path, plan: &dyn Fn(Option<&Front>) -> Plan, kind: Kind) {
        self.seen.insert(id.to_string());
        let existing = match read_existing(path) {
            Ok(e) => e,
            Err(e) => return self.skip(path, format!("读不了这个文件：{e}")),
        };
        let text = match compose(existing.as_ref().map(|e| e.text.as_str()), plan, self.now) {
            Ok(t) => t,
            Err(reason) => return self.skip(path, format!("{reason}，没有改动；修好或删掉这个文件后再导出")),
        };
        if existing.as_ref().is_some_and(|e| e.text == text) {
            self.report.unchanged += 1;
            return;
        }
        match replace(path, existing.as_ref(), &text, self.hook) {
            Ok(Replace::Done) if existing.is_none() => self.report.created += 1,
            Ok(Replace::Done) if kind == Kind::Emptied => self.report.emptied += 1,
            Ok(Replace::Done) => self.report.updated += 1,
            Ok(Replace::Skipped(reason)) => self.skip(path, reason),
            Err(e) => self.skip(path, format!("写入失败：{e}")),
        }
    }

    fn all(&mut self, lib: &Library) -> Result<(), Error> {
        let facets = lib.annotation_facets()?;
        for issue in &facets.issues {
            let (paper, date) = (&issue.paper, &issue.date);
            let label = paper_label(paper);
            let folder_name = sanitize(&format!("{date} {label}"), 60);
            let issue_id = format!("{paper}/{date}");
            let index_path = self.path_for(&issue_id, None, &folder_name);
            let index_stem = index_path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();

            let mut entries = Vec::new();
            let mut issue_tags: Vec<String> = Vec::new();
            let mut issue_text: Option<String> = None;
            for a in facets
                .articles
                .iter()
                .filter(|a| &a.paper == paper && &a.date == date)
            {
                let rows = all_rows(
                    lib,
                    &AnnotationQuery {
                        paper: Some(paper.clone()),
                        date: Some(date.clone()),
                        slug: Some(a.slug.clone()),
                        ..Default::default()
                    },
                )?;
                if rows.is_empty() {
                    continue;
                }
                let count = rows.len();
                let mut article_tags = Vec::new();
                if let Some(id) = rows.iter().find_map(|r| r.article_id) {
                    article_tags = lib.article_tags(id)?;
                }
                if let Some(id) = rows.iter().find_map(|r| r.issue_id) {
                    issue_tags = lib.issue_tags(id)?;
                }
                let doc = build_article(paper, date, &a.slug, rows, &article_tags);
                issue_text = issue_text.or(doc.issue.clone());
                let page = doc.page.clone().unwrap_or_default();
                let stem = if page.is_empty() {
                    doc.title.clone()
                } else {
                    format!("{page} {}", doc.title)
                };
                let path = self.path_for(&doc.id, Some(&folder_name), &stem);
                let (head, tail) = article_front(&doc);
                let tags = doc.tags.clone();
                let block = article_block(&doc, &index_stem, self.opts.callout);
                self.report.annotations += count as u32;
                self.write(
                    &doc.id,
                    &path,
                    &|_| Plan {
                        head: head.clone(),
                        tags: Some(tags.clone()),
                        tail: tail.clone(),
                        block: block.clone(),
                    },
                    Kind::Normal,
                );
                entries.push(IssueEntry {
                    page,
                    title: doc.title,
                    stem: self
                        .scan
                        .files
                        .get(&doc.id)
                        .map(|f| f.path.clone())
                        .unwrap_or(path)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    count,
                });
            }

            // 整期笔记，和归不到文章的标注：看整期，只留这两类
            let (mut notes, mut others) = (Vec::new(), Vec::new());
            for row in all_rows(
                lib,
                &AnnotationQuery {
                    paper: Some(paper.clone()),
                    date: Some(date.clone()),
                    ..Default::default()
                },
            )? {
                let a = row.annotation;
                if matches!(a.target, Target::Issue) {
                    notes.push(a);
                } else if a.source.article_slug.is_none() {
                    others.push(a);
                }
            }
            self.report.annotations += (notes.len() + others.len()) as u32;
            if entries.is_empty() && notes.is_empty() && others.is_empty() {
                continue;
            }
            notes.sort_by_key(order_key);
            others.sort_by_key(order_key);
            let source_issue = issue_text.or_else(|| {
                notes
                    .first()
                    .or(others.first())
                    .and_then(|a| issue_label(&a.source))
            });
            let doc = IssueDoc {
                id: issue_id.clone(),
                paper: paper.clone(),
                date: date.clone(),
                issue: source_issue,
                tags: clean_tags(issue_tags.iter().map(String::as_str)),
                entries,
                notes,
                others,
            };
            let (head, tail) = issue_front(&doc);
            let block = issue_block(&doc, self.opts.callout);
            let tags = doc.tags.clone();
            self.write(
                &issue_id,
                &index_path,
                &|_| Plan {
                    head: head.clone(),
                    tags: Some(tags.clone()),
                    tail: tail.clone(),
                    block: block.clone(),
                },
                Kind::Normal,
            );
        }
        Ok(())
    }

    /// 文件夹里本程序生成、但这次没有标注可写的文章和期：区块改成「没有标注」，文件和「我的补充」都留着。
    fn empty_the_rest(&mut self) {
        let mut rest: Vec<(String, crate::io::Found)> = self
            .scan
            .files
            .iter()
            .filter(|(id, _)| !self.seen.contains(*id))
            .map(|(id, f)| (id.clone(), f.clone()))
            .collect();
        rest.sort_by(|a, b| a.1.path.cmp(&b.1.path));
        for (id, found) in rest {
            let kind = match found.kind.as_str() {
                _ if id.starts_with("summary/") => continue, // 临时汇总，不随完整导出改动
                k @ ("wsj-article" | "wsj-issue" | "wsj-vocab" | "wsj-summary") => k.to_string(),
                _ => continue,
            };
            let plan = move |front: Option<&Front>| {
                let title = front
                    .and_then(|f| f.scalar("title"))
                    .or_else(|| {
                        let date = front.and_then(|f| f.scalar("date"))?;
                        let paper = front.and_then(|f| f.scalar("paper"))?;
                        Some(format!("{date} {}", paper_label(&paper)))
                    })
                    .unwrap_or_default();
                let (head, tags, block) = match kind.as_str() {
                    "wsj-article" => (
                        vec![("highlights", "highlights: 0".to_string())],
                        Some(Vec::new()),
                        empty_article_block(&title),
                    ),
                    "wsj-issue" => (
                        vec![
                            ("articles", "articles: 0".to_string()),
                            ("highlights", "highlights: 0".to_string()),
                        ],
                        Some(Vec::new()),
                        empty_issue_block(&title),
                    ),
                    "wsj-vocab" => (
                        vec![("words", "words: 0".to_string())],
                        None,
                        empty_vocab_block(),
                    ),
                    _ => (
                        vec![("count", "count: 0".to_string())],
                        None,
                        empty_summary_block(&title),
                    ),
                };
                Plan { head, tags, tail: Vec::new(), block }
            };
            self.write(&id, &found.path, &plan, Kind::Emptied);
        }
    }
}

fn build_article(
    paper: &str,
    date: &str,
    slug: &str,
    rows: Vec<duibao_library::AnnotationRow>,
    article_tags: &[String],
) -> ArticleDoc {
    let annotations: Vec<Annotation> = rows.into_iter().map(|r| r.annotation).collect();
    let latest = annotations
        .iter()
        .max_by(|a, b| a.updated_at.cmp(&b.updated_at))
        .map(|a| a.source.clone())
        .expect("至少一条");
    let tags = clean_tags(
        article_tags
            .iter()
            .map(String::as_str)
            .chain(annotations.iter().flat_map(|a| a.tags.iter().map(String::as_str))),
    );
    let (mut marks, mut notes): (Vec<_>, Vec<_>) = annotations
        .into_iter()
        .partition(|a| matches!(a.target, Target::Range { .. }));
    marks.sort_by_key(order_key);
    notes.sort_by_key(order_key);
    ArticleDoc {
        id: format!("{paper}/{date}/{slug}"),
        paper: paper.into(),
        date: date.into(),
        slug: slug.into(),
        issue: issue_label(&latest),
        page: latest.page_label.clone().filter(|p| !p.trim().is_empty()),
        section: latest.section.clone(),
        title: latest
            .title
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| slug.to_string()),
        authors: latest.authors.clone(),
        tags,
        marks,
        notes,
    }
}
