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
    let issue = import(
        &dir,
        &mut lib,
        "pdf",
        DATE,
        &[article("A1-x", "X", &["Text."])],
    );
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
    assert!(
        fs::metadata(folder.join("原版.pdf"))
            .unwrap()
            .permissions()
            .readonly()
    );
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

/// 用 Windows 权限让某个文件夹「存在但读不了属性」，离开作用域时还原。
#[cfg(windows)]
struct Unreadable {
    parent: std::path::PathBuf,
    folder: std::path::PathBuf,
}

#[cfg(windows)]
impl Unreadable {
    fn new(folder: &std::path::Path) -> Self {
        let parent = folder.parent().unwrap().to_path_buf();
        let this = Unreadable {
            parent,
            folder: folder.to_path_buf(),
        };
        this.acl(&this.parent, "/deny", "*S-1-1-0:(RD)");
        this.acl(&this.folder, "/deny", "*S-1-1-0:(RA)");
        assert_eq!(
            fs::metadata(folder).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied,
            "没能造出读不了的目录"
        );
        this
    }

    fn acl(&self, path: &std::path::Path, mode: &str, rule: &str) {
        let out = std::process::Command::new("icacls")
            .arg(path)
            .args([mode, rule])
            .output()
            .unwrap();
        assert!(out.status.success(), "icacls 失败");
    }
}

#[cfg(windows)]
impl Drop for Unreadable {
    fn drop(&mut self) {
        // 先放开上级才能改里面的权限
        self.acl(&self.parent, "/remove:d", "*S-1-1-0");
        self.acl(&self.folder, "/remove:d", "*S-1-1-0");
    }
}

#[cfg(windows)]
#[test]
fn unreadable_issue_folder_is_an_error_not_a_success() {
    for erase in [false, true] {
        let (_dir, mut lib, id) = setup();
        let folder = lib.issue_dir(id).unwrap();
        {
            let _guard = Unreadable::new(&folder);
            assert!(lib.remove_issue(id, erase).is_err(), "erase={erase}");
            assert!(lib.issue(id).is_ok(), "书架上这一期不能没了");
            assert!(lib.toc(id).is_ok());
            assert!(lib.find_article(DATE, "A1-harbor").unwrap().is_some());
        }
        // 放开权限后文件夹原封不动，之后可以正常删除
        assert!(folder.join("原版.pdf").exists());
        assert!(lib.remove_issue(id, erase).is_ok());
    }
}

/// 05：递归删除被占用的文件打断后，时间记录必须还在，解除占用后能继续清理。
#[cfg(windows)]
#[test]
fn an_interrupted_erase_keeps_its_stamp_so_the_purge_can_finish_it() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_dir, mut lib, id) = setup();
    let issue = lib.issue_dir(id).unwrap();
    for name in ["a.bin", "b.bin", "页面/p.bin", "图片/q.bin"] {
        let path = issue.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }
    let trashed = lib.trash_dir().join(issue.file_name().unwrap());

    // 先移进回收站，再占住其中一个文件，不许别人删除
    lib.remove_issue(id, false).unwrap();
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(trashed.join("原版.pdf"))
        .unwrap();
    // 期限到了，开始清理
    let later =
        time::OffsetDateTime::now_utc() + time::Duration::days(duibao_library::TRASH_KEEP_DAYS + 1);
    assert_eq!(duibao_library::purge_trash(lib.root(), later).unwrap(), 0);
    assert!(
        trashed.join(".删除于").exists(),
        "清理被占用的文件打断后，时间记录不能先被删掉"
    );
    drop(handle);
    assert_eq!(duibao_library::purge_trash(lib.root(), later).unwrap(), 1);
    assert!(!trashed.exists());
}
