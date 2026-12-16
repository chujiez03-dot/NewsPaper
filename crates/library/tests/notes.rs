//! 标注、搜索、书签、标签、进度、设置。

mod common;

use common::*;
use duibao_contracts::annotation::{Color, MarkStyle, Target};
use duibao_library::{AnnotationFilter, Flag, HitKind, Library, SearchQuery};
use tempfile::TempDir;

const TEXT: &str = "😀 Employers say a role often reassigned is the quieter job disruptor.";

fn setup() -> (TempDir, Library, i64, i64) {
    let (dir, mut lib) = open();
    let a = article("A1-hiring", "Sample Topic", &[TEXT]);
    let issue = import(&dir, &mut lib, "pdf", DATE, &[a]);
    let article_id = lib.find_article(DATE, "A1-hiring").unwrap().unwrap();
    (dir, lib, issue, article_id)
}

fn find(lib: &Library, text: &str) -> Vec<HitKind> {
    let q = SearchQuery {
        text: text.into(),
        ..Default::default()
    };
    lib.search(&q).unwrap().iter().map(|h| h.kind).collect()
}

#[test]
fn annotation_round_trip_and_undo() {
    let (_dir, mut lib, issue, article_id) = setup();
    let mut a = mark("a1", "A1-hiring", "p1", TEXT, "role often reassigned");
    lib.save_annotation(&a).unwrap();
    a.permalink = "duibao://2026-12-16/A1-hiring/p1#c18-39".into();
    assert_eq!(lib.annotation("a1").unwrap(), a);

    a.note_markdown = Some("改过的笔记内容".into());
    lib.save_annotation(&a).unwrap();
    assert_eq!(find(&lib, "改过的"), [HitKind::Note]);
    assert!(find(&lib, "招聘冻结").is_empty());

    let by = |f: AnnotationFilter| lib.annotations(&f).unwrap().len();
    assert_eq!(by(AnnotationFilter::default()), 1);
    assert_eq!(
        by(AnnotationFilter {
            issue_id: Some(issue),
            article_id: Some(article_id),
            color_id: Some(2),
            tag: Some("ai".into()),
            date_from: Some(DATE.into()),
            date_to: Some(DATE.into()),
            section: Some("Page One".into()),
            author: Some("Test Author".into()),
            include_deleted: false,
        }),
        1
    );
    assert_eq!(
        by(AnnotationFilter {
            author: Some("Nobody".into()),
            ..Default::default()
        }),
        0
    );

    lib.delete_annotation("a1").unwrap();
    assert!(
        lib.annotations(&AnnotationFilter::default())
            .unwrap()
            .is_empty()
    );
    assert!(find(&lib, "改过的").is_empty());
    lib.restore_annotation("a1").unwrap();
    assert_eq!(find(&lib, "改过的"), [HitKind::Note]);

    // 删掉整期后标注和出处还在
    lib.delete_issue(issue).unwrap();
    let kept = lib.annotation("a1").unwrap();
    assert_eq!(kept.source.title.as_deref(), Some("Sample Topic"));
    assert_eq!(kept.permalink, a.permalink);
}

#[test]
fn issue_note_has_no_article() {
    let (_dir, mut lib, ..) = setup();
    let mut a = mark("n1", "A1-hiring", "p1", TEXT, "role");
    a.target = Target::Issue;
    a.color = None;
    a.source.article_slug = None;
    lib.save_annotation(&a).unwrap();
    assert_eq!(
        lib.annotation("n1").unwrap().permalink,
        "duibao://2026-12-16"
    );
}

#[test]
fn search_text_notes_tags_and_filters() {
    let (_dir, mut lib, issue, article_id) = setup();
    lib.save_annotation(&mark("a1", "A1-hiring", "p1", TEXT, "quieter job"))
        .unwrap();

    assert_eq!(find(&lib, "quieter"), [HitKind::Article, HitKind::Note]);
    // 少于 3 个字走 LIKE
    assert_eq!(find(&lib, "招聘"), [HitKind::Note]);
    assert_eq!(find(&lib, "招聘冻结"), [HitKind::Note]);
    // 标注上的标签
    assert_eq!(find(&lib, "AI"), [HitKind::Tag]);
    // 引号、百分号、下划线不当语法用
    assert!(find(&lib, "\"unclosed AND (").is_empty());
    assert!(find(&lib, "%").is_empty());
    assert!(find(&lib, "_").is_empty());
    assert!(find(&lib, "  ").is_empty());

    lib.set_article_tags(article_id, &["就业".into()]).unwrap();
    lib.set_issue_tags(issue, &["就业".into()]).unwrap();
    assert_eq!(find(&lib, "就业"), [HitKind::Tag, HitKind::Tag]);

    let q = |from: &str, section: &str| SearchQuery {
        text: "quieter".into(),
        date_from: Some(from.into()),
        section: Some(section.into()),
        ..Default::default()
    };
    assert_eq!(lib.search(&q(DATE, "Page One")).unwrap().len(), 2);
    assert!(lib.search(&q("2026-12-17", "Page One")).unwrap().is_empty());
    assert!(lib.search(&q(DATE, "Opinion")).unwrap().is_empty());
}

#[test]
fn tags_rename_merge_delete() {
    let (_dir, mut lib, issue, article_id) = setup();
    lib.set_article_tags(article_id, &["AI".into(), "Jobs".into()])
        .unwrap();
    lib.set_issue_tags(issue, &["jobs".into()]).unwrap();
    let id = |lib: &Library, name: &str| {
        let tags = lib.tags().unwrap();
        tags.iter().find(|t| t.name == name).unwrap().id
    };
    let jobs = id(&lib, "Jobs");
    lib.rename_tag(jobs, "ai").unwrap();
    let tags = lib.tags().unwrap();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].count, 2);
    assert_eq!(lib.article_tags(article_id).unwrap(), ["AI"]);
    assert_eq!(lib.issue_tags(issue).unwrap(), ["AI"]);
    lib.delete_tag(tags[0].id).unwrap();
    assert!(lib.article_tags(article_id).unwrap().is_empty());
}

#[test]
fn bookmarks_flags_progress_settings() {
    let (_dir, mut lib, issue, article_id) = setup();

    let b = lib.add_bookmark(article_id, "p1", Some("要点")).unwrap();
    assert!(lib.add_bookmark(article_id, "p9", None).is_err());
    assert_eq!(
        lib.bookmarks().unwrap()[0].source.title.as_deref(),
        Some("Sample Topic")
    );
    lib.delete_bookmark(b).unwrap();
    assert!(lib.bookmarks().unwrap().is_empty());
    lib.restore_bookmark(b).unwrap();
    assert_eq!(lib.bookmarks().unwrap().len(), 1);

    lib.set_flag(article_id, Flag::Starred, true).unwrap();
    assert_eq!(lib.flagged(Flag::Starred).unwrap().len(), 1);
    assert!(lib.flagged(Flag::ReadLater).unwrap().is_empty());

    assert!(lib.last_read(None).unwrap().is_none());
    lib.save_progress(article_id, Some("p1"), 1.5, true)
        .unwrap();
    lib.save_progress(article_id, Some("p1"), 0.2, false)
        .unwrap();
    lib.add_reading_time(article_id, DATE, 20).unwrap();
    lib.add_reading_time(article_id, DATE, 5).unwrap();
    let p = lib.last_read(Some(issue)).unwrap().unwrap();
    assert_eq!((p.fraction, p.finished, p.total_seconds), (0.2, true, 25));
    assert_eq!(lib.issue(issue).unwrap().finished_count, 1);

    let size = serde_json::json!(22);
    lib.set_setting("font_size", &size).unwrap();
    lib.set_issue_setting(issue, "font_size", &size).unwrap();
    assert_eq!(lib.setting("font_size").unwrap(), Some(size.clone()));
    assert_eq!(lib.issue_setting(issue, "font_size").unwrap(), Some(size));
    lib.set_setting("font_size", &serde_json::Value::Null)
        .unwrap();
    assert_eq!(lib.setting("font_size").unwrap(), None);
}

#[test]
fn colors_limit_hotkey_and_soft_delete() {
    let (_dir, mut lib, ..) = setup();
    let new = |key| Color {
        id: 0,
        name: "新".into(),
        hex: "#000000".into(),
        style: MarkStyle::Wavy,
        hotkey: key,
    };
    let id = lib.save_color(&new(Some(1))).unwrap();
    let colors = lib.colors().unwrap();
    assert_eq!(colors.len(), 7);
    assert_eq!(colors[0].hotkey, None, "快捷键应挪给新颜色");
    lib.save_color(&new(None)).unwrap();
    lib.save_color(&new(None)).unwrap();
    assert!(lib.save_color(&new(None)).is_err());

    let mut a = mark("a1", "A1-hiring", "p1", TEXT, "role");
    a.color.as_mut().unwrap().id = id;
    lib.save_annotation(&a).unwrap();
    lib.delete_color(id).unwrap();
    assert_eq!(lib.colors().unwrap().len(), 8);
    assert_eq!(lib.annotation("a1").unwrap().color.unwrap().id, id);
}
