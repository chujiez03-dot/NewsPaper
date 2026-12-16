//! 手工构造的一期报纸。
#![allow(dead_code)]

use duibao_contracts::annotation::{Annotation, Color, MarkStyle, Position, Source, Target};
use duibao_contracts::article::{Article, Figure, FigureKind, Paragraph, ParagraphKind};
use duibao_contracts::common::{Rect, SourceRegion};
use duibao_contracts::issue::{IssueManifest, PageSummary, Section};
use duibao_contracts::page::PageKind;
use duibao_library::{Library, Stage};
use std::fs;
use tempfile::TempDir;

pub const PAPER: &str = "The Wall Street Journal";
pub const DATE: &str = "2026-12-16";

fn region() -> SourceRegion {
    SourceRegion {
        page_label: "A1".into(),
        rect: Rect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        },
    }
}

pub fn paragraph(id: &str, kind: ParagraphKind, text: &str) -> Paragraph {
    Paragraph {
        id: id.into(),
        kind,
        text: text.into(),
        regions: vec![region()],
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
            .map(|(i, t)| paragraph(&format!("p{}", i + 1), ParagraphKind::Body, t))
            .collect(),
        figures: Vec::new(),
        word_count: 10,
        confidence: 0.9,
        warnings: Vec::new(),
    }
}

pub fn figure(id: &str, after: Option<&str>) -> Figure {
    Figure {
        id: id.into(),
        kind: FigureKind::Photo,
        is_lead: after.is_none(),
        after_paragraph: after.map(Into::into),
        path: format!("图片/{id}.webp"),
        width_px: 100,
        height_px: 50,
        caption: Some("A <caption>".into()),
        credit: Some("AP".into()),
        source: region(),
    }
}

pub fn manifest(date: &str, articles: &[Article]) -> IssueManifest {
    let mut sections: Vec<Section> = Vec::new();
    for a in articles {
        match sections.iter_mut().find(|s| s.name == a.section) {
            Some(s) => s.article_slugs.push(a.slug.clone()),
            None => sections.push(Section {
                name: a.section.clone(),
                article_slugs: vec![a.slug.clone()],
            }),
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
        whats_news: vec!["Something happened.".into()],
        pages: vec![PageSummary {
            label: "A1".into(),
            kind: PageKind::News,
            thumbnail_path: "页面/A1.thumb.webp".into(),
            image_path: "页面/A1.webp".into(),
        }],
    }
}

pub fn open() -> (TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::open(dir.path().join("库")).unwrap();
    (dir, lib)
}

/// 用 `content` 当 PDF 内容入库。
pub fn import(
    dir: &TempDir,
    lib: &mut Library,
    content: &str,
    date: &str,
    articles: &[Article],
) -> i64 {
    let pdf = dir.path().join("in.pdf");
    fs::write(&pdf, content).unwrap();
    let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
        panic!("重复文件");
    };
    lib.commit(staging, &manifest(date, articles), articles)
        .unwrap()
}

/// 在某篇的某段上划线。
pub fn mark(id: &str, slug: &str, pid: &str, text: &str, quote: &str) -> Annotation {
    let byte = text.find(quote).unwrap();
    let start = text[..byte].chars().count();
    let end = start + quote.chars().count();
    Annotation {
        schema_version: 1,
        id: id.into(),
        target: Target::Range {
            start: Position {
                paragraph_id: pid.into(),
                offset: start as u32,
            },
            end: Position {
                paragraph_id: pid.into(),
                offset: end as u32,
            },
            quote: quote.into(),
            prefix: text[..byte]
                .chars()
                .rev()
                .take(30)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect(),
            suffix: text[byte + quote.len()..].chars().take(30).collect(),
            anchored: true,
        },
        color: Some(Color {
            id: 2,
            name: "重点".into(),
            hex: "#f08080".into(),
            style: MarkStyle::Highlight,
            hotkey: Some(2),
        }),
        tags: vec!["AI".into()],
        note_markdown: Some("招聘冻结的信号".into()),
        source: Source {
            paper: PAPER.into(),
            date: DATE.into(),
            volume: None,
            number: None,
            page_label: Some("A1".into()),
            section: Some("Page One".into()),
            article_slug: Some(slug.into()),
            title: Some("Sample Topic".into()),
            subtitle: None,
            authors: vec!["Test Author".into()],
            regions: vec![region()],
        },
        reading_seconds: 30,
        created_at: "2026-12-16T08:00:00Z".into(),
        updated_at: "2026-12-16T08:00:00Z".into(),
        deleted_at: None,
        permalink: String::new(),
    }
}
