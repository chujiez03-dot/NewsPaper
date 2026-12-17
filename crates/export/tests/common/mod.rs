//! 手工构造的报纸和标注，全部是编造的内容。
#![allow(dead_code)]

use duibao_contracts::annotation::{Annotation, Color, MarkStyle, Position, Source, Target};
use duibao_contracts::article::{Article, Paragraph, ParagraphKind};
use duibao_contracts::common::{Rect, SourceRegion};
use duibao_contracts::issue::{IssueManifest, PageSummary, Section};
use duibao_contracts::page::PageKind;
use duibao_library::{Library, Stage};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub const PAPER: &str = "The Wall Street Journal";
pub const DATE: &str = "2026-12-16";
pub const NOW: &str = "2026-12-17T09:41:00Z";
pub const LATER: &str = "2026-12-18T10:00:00Z";

pub const P1: &str = "Lanterns drifted over the harbor while the ferry waited. \
    SECRET-UNMARKED-SENTENCE never appears in an export.";
pub const P2: &str = "The orchard keeper counted 40% more pears this year.";

fn region() -> SourceRegion {
    SourceRegion {
        page_label: "A1".into(),
        rect: Rect { x: 1.0, y: 2.0, width: 3.0, height: 4.0 },
    }
}

pub fn article(slug: &str, title: &str, texts: &[&str]) -> Article {
    Article {
        schema_version: 1,
        slug: slug.into(),
        issue_date: DATE.into(),
        page_label: "A1".into(),
        section: "Page One".into(),
        title: title.into(),
        subtitle: None,
        authors: vec!["Test Author".into()],
        regions: vec![region()],
        paragraphs: texts
            .iter()
            .enumerate()
            .map(|(i, t)| Paragraph {
                id: format!("p{}", i + 1),
                kind: ParagraphKind::Body,
                text: (*t).into(),
                regions: vec![region()],
            })
            .collect(),
        figures: Vec::new(),
        word_count: 10,
        confidence: 0.9,
        warnings: Vec::new(),
    }
}

pub fn manifest(date: &str, articles: &[Article]) -> IssueManifest {
    let mut sections: Vec<Section> = Vec::new();
    for a in articles {
        match sections.iter_mut().find(|s| s.name == a.section) {
            Some(s) => s.article_slugs.push(a.slug.clone()),
            None => sections.push(Section { name: a.section.clone(), article_slugs: vec![a.slug.clone()] }),
        }
    }
    IssueManifest {
        schema_version: 1,
        paper: PAPER.into(),
        date: date.into(),
        weekend: false,
        volume: Some("CCLXXXVIII".into()),
        number: Some("142".into()),
        sections,
        whats_news: Vec::new(),
        pages: vec![PageSummary {
            label: "A1".into(),
            kind: PageKind::News,
            thumbnail_path: "页面/A1.thumb.webp".into(),
            image_path: "页面/A1.webp".into(),
        }],
    }
}

pub struct Env {
    pub dir: TempDir,
    pub lib: Library,
    /// 导出文件夹（已创建）
    pub out: PathBuf,
}

pub fn env(articles: &[Article]) -> Env {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Library::open(dir.path().join("库")).unwrap();
    let pdf = dir.path().join("in.pdf");
    fs::write(&pdf, "pdf").unwrap();
    let Stage::New(staging) = lib.stage(&pdf).unwrap() else { panic!("重复") };
    lib.commit(staging, &manifest(DATE, articles), articles).unwrap();
    let out = dir.path().join("笔记");
    fs::create_dir_all(&out).unwrap();
    Env { dir, lib, out }
}

fn color(id: i64) -> Color {
    Color { id, name: String::new(), hex: "#000000".into(), style: MarkStyle::Highlight, hotkey: None }
}

/// 在某篇的某段上划线；颜色 1 = 引文，2 = 重点，3 = 例子。
pub fn mark(id: &str, slug: &str, title: &str, pid: &str, text: &str, quote: &str, color_id: i64) -> Annotation {
    let byte = text.find(quote).expect("quote in text");
    let start = text[..byte].chars().count();
    Annotation {
        schema_version: 1,
        id: id.into(),
        target: Target::Range {
            start: Position { paragraph_id: pid.into(), offset: start as u32 },
            end: Position { paragraph_id: pid.into(), offset: (start + quote.chars().count()) as u32 },
            quote: quote.into(),
            prefix: String::new(),
            suffix: String::new(),
            anchored: true,
        },
        color: Some(color(color_id)),
        tags: Vec::new(),
        note_markdown: None,
        source: source(slug, title),
        reading_seconds: 0,
        created_at: "2026-12-16T08:00:00Z".into(),
        updated_at: "2026-12-16T08:00:00Z".into(),
        deleted_at: None,
        permalink: String::new(),
    }
}

pub fn source(slug: &str, title: &str) -> Source {
    Source {
        paper: PAPER.into(),
        date: DATE.into(),
        volume: Some("CCLXXXVIII".into()),
        number: Some("142".into()),
        page_label: Some("A1".into()),
        section: Some("Page One".into()),
        article_slug: Some(slug.into()),
        title: Some(title.into()),
        subtitle: None,
        authors: vec!["Test Author".into()],
        regions: vec![region()],
    }
}

pub fn scoped(id: &str, scope: Target, slug: Option<&str>, note: &str) -> Annotation {
    let mut a = mark(id, "x", "x", "p1", "abc", "abc", 1);
    a.target = scope;
    a.color = None;
    a.note_markdown = Some(note.into());
    a.source.article_slug = slug.map(Into::into);
    a
}

/// 导出文件夹里所有文件（相对路径，排序），不含 .obsidian 等隐藏项。
pub fn files(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() { walk(&p, out) } else { out.push(p) }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

/// 导出文件夹里的所有内容：路径 → 字节 + 修改时间，用来比较两次导出是否完全一致。
pub fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    files(root)
        .into_iter()
        .map(|p| {
            let m = fs::metadata(&p).unwrap().modified().unwrap();
            let b = fs::read(&p).unwrap();
            (p, b, m)
        })
        .collect()
}
