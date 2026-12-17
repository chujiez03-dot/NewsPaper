//! 重新识别和备份。

mod common;

use common::*;
use duibao_contracts::annotation::{Position, Target};
use duibao_library::{Flag, RelayoutReport};
use std::fs;

const FIRST: &str = "招聘放缓 😀 is real.";
const SECOND: &str = "A role often reassigned is the quieter job disruptor of all.";
const GONE: &str = "This sentence will disappear entirely from the new version.";

fn pos(pid: &str, offset: u32) -> Position {
    Position {
        paragraph_id: pid.into(),
        offset,
    }
}

#[test]
fn relayout_keeps_annotations_and_marks() {
    let (dir, mut lib) = open();
    let old = [
        article("A1-hiring", "Sample Topic", &[FIRST, SECOND, GONE]),
        article(
            "A1-tail",
            "Tail",
            &["Moved into the first article by the new layout."],
        ),
    ];
    let issue = import(&dir, &mut lib, "pdf", DATE, &old);
    let id = lib.find_article(DATE, "A1-hiring").unwrap().unwrap();
    let tail = lib.find_article(DATE, "A1-tail").unwrap().unwrap();

    lib.save_annotation(&mark("keep", "A1-hiring", "p2", SECOND, "quieter job"))
        .unwrap();
    lib.save_annotation(&mark("emoji", "A1-hiring", "p1", FIRST, "😀 is"))
        .unwrap();
    lib.save_annotation(&mark("lost", "A1-hiring", "p3", GONE, "disappear entirely"))
        .unwrap();
    lib.save_annotation(&mark(
        "moved",
        "A1-tail",
        "p1",
        &old[1].paragraphs[0].text,
        "Moved into the first article",
    ))
    .unwrap();
    lib.set_flag(id, Flag::Starred, true).unwrap();
    lib.set_article_tags(id, &["AI".into()]).unwrap();
    lib.save_progress(id, Some("p2"), 0.5, false).unwrap();
    lib.add_bookmark(id, "p2", None).unwrap();

    // 新版本：多出一段导语，段落号整体后移；第二篇并进第一篇；slug 变了
    let new = [article(
        "A1-ai-hiring",
        "Sample Topic",
        &[
            "A new opening paragraph.",
            FIRST,
            SECOND,
            "Moved into the first article by the new layout.",
        ],
    )];
    let report = lib.relayout(issue, &manifest(DATE, &new), &new).unwrap();
    assert_eq!(
        report,
        RelayoutReport {
            matched: 1,
            added: 0,
            removed: 1,
            anchored: 3,
            unanchored: 1,
        }
    );

    assert_eq!(lib.find_article(DATE, "A1-ai-hiring").unwrap(), Some(id));
    let range = |name: &str| match lib.annotation(name).unwrap().target {
        Target::Range {
            start,
            end,
            anchored,
            ..
        } => (start, end, anchored),
        _ => panic!(),
    };
    let at = SECOND.find("quieter").unwrap() as u32;
    assert_eq!(range("keep"), (pos("p3", at), pos("p3", at + 11), true));
    // 偏移按码点：汉字和 emoji 各算 1
    assert_eq!(range("emoji"), (pos("p2", 5), pos("p2", 9), true));
    assert!(!range("lost").2);
    assert_eq!(range("moved").0, pos("p4", 0));
    let moved = lib.annotation("moved").unwrap();
    assert!(moved.permalink.contains("/A1-ai-hiring/p4#c0-28"));

    let record = lib.article(id).unwrap();
    assert!(record.starred);
    assert_eq!(lib.article_tags(id).unwrap(), ["AI"]);
    assert_eq!(
        lib.progress(id).unwrap().unwrap().pid.as_deref(),
        Some("p3")
    );
    assert_eq!(lib.bookmarks().unwrap()[0].pid, "p3");
    assert!(lib.article(tail).is_err());

    let folder = lib.issue_dir(issue).unwrap().join("文章");
    assert!(folder.join("A1-ai-hiring.html").exists());
    assert!(!folder.join("A1-hiring.html").exists());
    assert!(!folder.join("A1-tail.html").exists());
}

#[test]
fn relayout_can_swap_slugs() {
    let (dir, mut lib) = open();
    let old = [
        article("A1-a", "Alpha", &["a"]),
        article("A1-b", "Beta", &["b"]),
    ];
    let issue = import(&dir, &mut lib, "pdf", DATE, &old);
    let alpha = lib.find_article(DATE, "A1-a").unwrap().unwrap();
    let new = [
        article("A1-b", "Alpha", &["a"]),
        article("A1-a", "Beta", &["b"]),
    ];
    lib.relayout(issue, &manifest(DATE, &new), &new).unwrap();
    assert_eq!(lib.find_article(DATE, "A1-b").unwrap(), Some(alpha));
    assert!(
        lib.relayout(issue, &manifest("2026-12-17", &new), &new)
            .is_err()
    );
}

#[test]
fn backup_weekly_keeps_eight() {
    let (dir, lib) = open();
    let notes = dir.path().join("obsidian/读报");
    fs::create_dir_all(notes.join("2026")).unwrap();
    fs::write(notes.join("2026/笔记.md"), "内容").unwrap();

    let backups = lib.root().join("备份");
    fs::create_dir_all(&backups).unwrap();
    for day in 1..=9 {
        fs::write(
            backups.join(format!("读报备份-2020010{day}-000000.zip")),
            "",
        )
        .unwrap();
    }
    fs::write(backups.join("别的文件.zip"), "").unwrap();

    let path = lib.backup_if_due(Some(&notes)).unwrap().expect("应备份");
    assert!(lib.backup_if_due(Some(&notes)).unwrap().is_none());

    let count = fs::read_dir(&backups).unwrap().count();
    assert_eq!(count, 9, "8 份备份 + 别的文件");
    assert!(!backups.join("读报备份-20200101-000000.zip").exists());

    // zip 中央目录里应有数据库和笔记
    let bytes = fs::read(path).unwrap();
    let has = |name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
    assert!(has("library.db"));
    assert!(has("笔记/2026/笔记.md"));
}

fn lone_issue() -> (tempfile::TempDir, duibao_library::Library, i64, i64) {
    let (dir, mut lib) = open();
    let old = [
        article("A1-one", "One", &[FIRST]),
        article("A1-two", "Two", &[SECOND]),
    ];
    let issue = import(&dir, &mut lib, "pdf", DATE, &old);
    let one = lib.find_article(DATE, "A1-one").unwrap().unwrap();
    lib.set_flag(one, Flag::Starred, true).unwrap();
    lib.set_article_tags(one, &["AI".into()]).unwrap();
    lib.save_progress(one, Some("p1"), 0.5, true).unwrap();
    (dir, lib, issue, one)
}

fn untouched(lib: &duibao_library::Library, issue: i64, one: i64) {
    assert_eq!(
        lib.toc(issue)
            .unwrap()
            .sections
            .iter()
            .map(|s| s.articles.len())
            .sum::<usize>(),
        2
    );
    assert!(lib.article_html(one).unwrap().exists());
    assert_eq!(lib.article_tags(one).unwrap().len(), 1);
    assert!(lib.progress(one).unwrap().is_some());
}

#[test]
fn an_empty_result_does_not_wipe_an_issue_that_has_articles() {
    let (_dir, mut lib, issue, one) = lone_issue();
    let empty: [duibao_contracts::article::Article; 0] = [];
    assert!(
        lib.relayout(issue, &manifest(DATE, &empty), &empty)
            .is_err()
    );
    untouched(&lib, issue, one);
}

#[test]
fn a_result_missing_listed_articles_is_refused() {
    let (_dir, mut lib, issue, one) = lone_issue();
    // 清单列了两篇，文章只给了一篇
    let both = [
        article("A1-one", "One", &[FIRST]),
        article("A1-two", "Two", &[SECOND]),
    ];
    let partial = [both[0].clone()];
    assert!(
        lib.relayout(issue, &manifest(DATE, &both), &partial)
            .is_err()
    );
    untouched(&lib, issue, one);
}

#[cfg(windows)]
#[test]
fn changing_only_the_case_of_a_slug_keeps_the_new_html() {
    let (dir, mut lib) = open();
    let old = [article("A1-News", "News", &[FIRST])];
    let issue = import(&dir, &mut lib, "pdf", DATE, &old);
    let new = [article("A1-news", "News", &[FIRST])];
    lib.relayout(issue, &manifest(DATE, &new), &new).unwrap();
    let id = lib.find_article(DATE, "A1-news").unwrap().unwrap();
    let html = lib.article_html(id).unwrap();
    assert!(html.exists(), "新生成的 HTML 被当作旧文件删掉了");
    assert!(fs::read_to_string(html).unwrap().contains("招聘放缓"));
}
