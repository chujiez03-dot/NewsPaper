mod common;

use common::*;
use duibao_library::{TRASH_KEEP_DAYS, purge_trash};
use std::fs;
use time::{Duration, OffsetDateTime};

fn deleted_issue() -> (tempfile::TempDir, duibao_library::Library) {
    let (dir, mut lib) = open();
    let articles = [article("A1-x", "X", &["unique wording"])];
    let id = import(&dir, &mut lib, "pdf", DATE, &articles);
    lib.delete_issue(id).unwrap();
    (dir, lib)
}

const FOLDER: &str = "回收站/2026-12-16 华尔街日报";

#[test]
fn delete_leaves_a_time_stamp() {
    let (_dir, lib) = deleted_issue();
    assert!(lib.root().join(FOLDER).join("原版.pdf").exists());
    assert!(lib.root().join(FOLDER).join(".删除于").exists());
}

#[test]
fn recent_trash_is_kept() {
    let (_dir, lib) = deleted_issue();
    let soon = OffsetDateTime::now_utc() + Duration::days(TRASH_KEEP_DAYS - 1);
    assert_eq!(purge_trash(lib.root(), soon).unwrap(), 0);
    assert!(lib.root().join(FOLDER).exists());
}

#[test]
fn old_trash_is_removed_even_with_read_only_pdf() {
    let (_dir, lib) = deleted_issue();
    let pdf = lib.root().join(FOLDER).join("原版.pdf");
    let mut permissions = fs::metadata(&pdf).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&pdf, permissions).unwrap();

    let later = OffsetDateTime::now_utc() + Duration::days(TRASH_KEEP_DAYS + 1);
    assert_eq!(purge_trash(lib.root(), later).unwrap(), 1);
    assert!(!lib.root().join(FOLDER).exists());
}

#[test]
fn purge_leaves_staging_issues_and_database_alone() {
    let (dir, mut lib) = open();
    let articles = [article("A1-x", "X", &["unique wording"])];
    let kept = import(&dir, &mut lib, "keep", "2026-12-15", &articles);
    let gone = import(&dir, &mut lib, "gone", DATE, &articles);
    lib.delete_issue(gone).unwrap();

    // 正在导入的暂存文件夹
    let staging = lib.root().join(".导入中/进行中");
    fs::create_dir_all(&staging).unwrap();
    fs::write(staging.join("原版.pdf"), "partial").unwrap();

    let later = OffsetDateTime::now_utc() + Duration::days(TRASH_KEEP_DAYS + 1);
    assert_eq!(purge_trash(lib.root(), later).unwrap(), 1);

    assert!(staging.join("原版.pdf").exists());
    assert!(lib.issue_dir(kept).unwrap().join("原版.pdf").exists());
    assert_eq!(lib.issues().unwrap().len(), 1);
}

#[test]
fn folder_without_our_stamp_is_never_touched() {
    let (_dir, lib) = open();
    let orphan = lib.root().join("回收站/手工放入");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("a.txt"), "x").unwrap();
    // 内容不是时间的标记文件，也不算我们的标记
    let odd = lib.root().join("回收站/乱写的标记");
    fs::create_dir_all(&odd).unwrap();
    fs::write(odd.join(".删除于"), "不是数字").unwrap();

    let now = OffsetDateTime::now_utc();
    for days in [0, TRASH_KEEP_DAYS + 1, 5 * TRASH_KEEP_DAYS] {
        assert_eq!(
            purge_trash(lib.root(), now + Duration::days(days)).unwrap(),
            0
        );
        assert!(
            orphan.join("a.txt").exists(),
            "第 {days} 天后手工放入的目录没了"
        );
        assert!(odd.exists());
    }
    assert!(!orphan.join(".删除于").exists(), "不能给未知目录写标记");
}

#[test]
fn missing_trash_folder_is_fine() {
    let (_dir, lib) = open();
    assert_eq!(
        purge_trash(lib.root(), OffsetDateTime::now_utc()).unwrap(),
        0
    );
}
