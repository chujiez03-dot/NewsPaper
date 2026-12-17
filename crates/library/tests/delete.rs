//! 删除一期：统计、移进回收站、彻底删除。数据全部手工编造。

mod common;

use common::*;
use duibao_library::{AnnotationQuery, IssueFootprint, Library, Removal};
use std::fs;
use tempfile::TempDir;

const ONE: &str = "Lanterns drifted over the harbor while the ferry waited.";
const TWO: &str = "The orchard keeper counted more pears this year.";

fn setup() -> (TempDir, Library, i64) {
    let (dir, mut lib) = open();
    let articles = [
        article("A1-harbor", "Harbor Lights", &[ONE]),
        article("A1-orchard", "Orchard Count", &[TWO]),
    ];
    let issue = import(&dir, &mut lib, "pdf", DATE, &articles);
    let mut a = mark("a", "A1-harbor", "p1", ONE, "Lanterns drifted");
    a.note_markdown = Some("灯笼的意象".into());
    lib.save_annotation(&a).unwrap();
    let mut b = mark("b", "A1-orchard", "p1", TWO, "orchard keeper");
    b.note_markdown = None;
    lib.save_annotation(&b).unwrap();
    let harbor = lib.find_article(DATE, "A1-harbor").unwrap().unwrap();
    lib.add_bookmark(harbor, "p1", Some("要点")).unwrap();
    lib.save_progress(harbor, Some("p1"), 1.0, true).unwrap();
    (dir, lib, issue)
}

fn kept(lib: &Library) -> usize {
    lib.annotation_page(&AnnotationQuery::default())
        .unwrap()
        .items
        .iter()
        .filter(|r| r.issue_id.is_none())
        .count()
}

#[test]
fn footprint_counts_what_the_reader_left() {
    let (_dir, lib, issue) = setup();
    let f = lib.issue_footprint(issue).unwrap();
    assert_eq!((f.read, f.total), (1, 2));
    assert_eq!((f.highlights, f.notes, f.bookmarks, f.words), (2, 1, 1, 0));
    assert!(f.last_annotation_change.is_some());
}

#[test]
fn footprint_of_an_untouched_issue_is_empty() {
    let (dir, mut lib) = open();
    let issue = import(&dir, &mut lib, "pdf", DATE, &[article("A1-x", "X", &["Text."])]);
    assert_eq!(
        lib.issue_footprint(issue).unwrap(),
        IssueFootprint {
            total: 1,
            ..Default::default()
        }
    );
}

#[test]
fn deleted_annotations_are_not_counted_but_count_as_a_change() {
    let (_dir, lib, issue) = setup();
    let before = lib.issue_footprint(issue).unwrap().last_annotation_change;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    lib.delete_annotation("b").unwrap();
    let f = lib.issue_footprint(issue).unwrap();
    assert_eq!(f.highlights, 1);
    assert!(f.last_annotation_change > before);
}

#[test]
fn remove_to_trash_keeps_files_in_trash_and_text_in_database() {
    let (_dir, mut lib, issue) = setup();
    assert_eq!(lib.remove_issue(issue, false).unwrap(), Removal::Trashed);
    let trashed = lib.trash_dir().join("2026-12-16 华尔街日报");
    assert!(trashed.join("原版.pdf").exists());
    assert!(lib.issues().unwrap().is_empty());
    assert_eq!(kept(&lib), 2);
}

#[test]
fn erase_removes_the_copy_even_when_read_only() {
    let (_dir, mut lib, issue) = setup();
    let folder = lib.issue_dir(issue).unwrap();
    assert!(fs::metadata(folder.join("原版.pdf")).unwrap().permissions().readonly());
    assert_eq!(lib.remove_issue(issue, true).unwrap(), Removal::Erased);
    assert!(!folder.exists());
    assert!(!lib.trash_dir().join("2026-12-16 华尔街日报").exists());
    assert!(lib.issues().unwrap().is_empty());
    assert_eq!(kept(&lib), 2, "标注文字仍在");
}

#[test]
fn removing_an_unknown_issue_fails_and_changes_nothing() {
    let (_dir, mut lib, issue) = setup();
    assert!(lib.remove_issue(issue + 100, true).is_err());
    assert_eq!(lib.issues().unwrap().len(), 1);
}
