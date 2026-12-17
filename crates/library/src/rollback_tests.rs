//! 需要模拟「改名失败」的测试：集成测试够不到内部接缝，所以放在 crate 里。

#[path = "../tests/common/mod.rs"]
mod common;

use crate::Error;
use common::*;
use rusqlite::Connection;
use std::fs;
use std::io;
use std::path::Path;
use time::{Duration, OffsetDateTime};

/// 让下一次提交必然失败：另一张表里有一行延迟检查的外键指着这一期。
fn trap_commit(lib: &crate::Library, issue_id: i64) {
    let conn = Connection::open(lib.root().join("library.db")).unwrap();
    conn.execute_batch(
        "CREATE TABLE trap (issue_id INTEGER REFERENCES issues(id) DEFERRABLE INITIALLY DEFERRED);",
    )
    .unwrap();
    conn.execute("INSERT INTO trap VALUES (?1)", [issue_id])
        .unwrap();
}

fn refuse(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::other("拒绝移动"))
}

fn far_future() -> OffsetDateTime {
    OffsetDateTime::now_utc() + Duration::days(crate::TRASH_KEEP_DAYS + 1)
}

#[test]
fn failed_commit_moves_the_folder_back() {
    let (dir, mut lib) = open();
    let id = import(&dir, &mut lib, "p", DATE, &[article("A1-x", "X", &["w"])]);
    let folder = lib.issue_dir(id).unwrap();
    trap_commit(&lib, id);
    assert!(lib.delete_issue(id).is_err());
    assert!(folder.join("原版.pdf").exists());
    assert!(lib.issue(id).is_ok());
    assert!(!folder.join(".删除于").exists());
}

#[test]
fn unconfirmed_delete_is_never_purged_and_both_errors_are_reported() {
    let (dir, mut lib) = open();
    let id = import(&dir, &mut lib, "p", DATE, &[article("A1-x", "X", &["w"])]);
    trap_commit(&lib, id);
    // 第一次改名（进回收站）成功，第二次（移回）失败
    let calls = std::cell::Cell::new(0);
    let flaky = |a: &Path, b: &Path| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            fs::rename(a, b)
        } else {
            refuse(a, b)
        }
    };
    let err = lib.move_to_trash_with(id, &flaky).unwrap_err();
    let Error::RollbackFailed {
        first,
        second,
        path,
    } = err
    else {
        panic!("应报告两次错误：{err:?}");
    };
    assert!(!first.is_empty() && second.contains("拒绝移动"));
    assert!(Path::new(&path).join("原版.pdf").exists());

    // 书架仍显示这一期；回收站无论推进多久都不能动这个文件夹
    assert!(lib.issue(id).is_ok());
    for step in 1..=3 {
        let at = OffsetDateTime::now_utc() + Duration::days(40 * step);
        crate::purge_trash(lib.root(), at).unwrap();
        assert!(
            Path::new(&path).join("原版.pdf").exists(),
            "第 {step} 次清理后原件没了"
        );
    }
}

#[test]
fn restart_puts_an_unconfirmed_delete_back() {
    let (dir, mut lib) = open();
    let id = import(&dir, &mut lib, "p", DATE, &[article("A1-x", "X", &["w"])]);
    let folder = lib.issue_dir(id).unwrap();
    trap_commit(&lib, id);
    let calls = std::cell::Cell::new(0);
    let flaky = |a: &Path, b: &Path| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            fs::rename(a, b)
        } else {
            refuse(a, b)
        }
    };
    assert!(lib.move_to_trash_with(id, &flaky).is_err());
    let root = lib.root().to_path_buf();
    drop(lib);
    let lib = crate::Library::open(&root).unwrap();
    assert!(folder.join("原版.pdf").exists());
    assert!(!folder.join(".删除待确认").exists());
    assert!(lib.issue(id).is_ok());
    let _ = far_future();
}

#[test]
fn failed_import_commit_and_failed_move_back_report_both() {
    let (dir, mut lib) = open();
    let pdf = dir.path().join("in.pdf");
    fs::write(&pdf, "x").unwrap();
    let crate::Stage::New(staging) = lib.stage(&pdf).unwrap() else {
        panic!()
    };
    let articles = [article("A1-x", "X", &["w"])];
    // 插入期之后立刻留下一条延迟检查、必然违反的外键：改名之后提交才失败
    Connection::open(lib.root().join("library.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE trap (r INTEGER REFERENCES issues(id) DEFERRABLE INITIALLY DEFERRED);
             CREATE TRIGGER boom AFTER INSERT ON issues BEGIN INSERT INTO trap VALUES (-1); END;",
        )
        .unwrap();
    let calls = std::cell::Cell::new(0);
    let flaky = |a: &Path, b: &Path| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            fs::rename(a, b)
        } else {
            refuse(a, b)
        }
    };
    let err = lib
        .commit_with(staging, &manifest(DATE, &articles), &articles, &flaky)
        .unwrap_err();
    assert!(matches!(err, Error::RollbackFailed { .. }), "{err:?}");
}

/// 06：读不了标记的元数据时，`Path::exists` 会说「没有」；检查函数必须把错误报出来。
#[cfg(windows)]
#[test]
fn an_unreadable_marker_is_an_error_not_an_absence() {
    let (_dir, lib) = open();
    let folder = lib.root().join("回收站/某期");
    fs::create_dir_all(&folder).unwrap();
    let marker = folder.join(".删除待确认");
    fs::write(&marker, "x").unwrap();
    let acl = |path: &Path, mode: &str, rule: &str| {
        let out = std::process::Command::new("icacls")
            .arg(path)
            .args([mode, rule])
            .output()
            .unwrap();
        assert!(out.status.success());
    };
    acl(&folder, "/deny", "*S-1-1-0:(RD)");
    acl(&marker, "/deny", "*S-1-1-0:(RA)");
    let seen = crate::trash::marker_present(&marker);
    let exists = marker.exists();
    acl(&folder, "/remove:d", "*S-1-1-0");
    acl(&marker, "/remove:d", "*S-1-1-0");
    assert!(!exists, "前提：exists() 把权限错误当成不存在");
    assert!(seen.is_err(), "权限错误必须上报，不能当作没有标记");
}

/// 09：第一次移动成功后，旧的暂存路径不再归这次导入。移回失败时，别人在那里
/// 新建的目录不能被析构函数删掉。
#[test]
fn a_failed_move_back_does_not_delete_whatever_reused_the_staging_path() {
    let (dir, mut lib) = open();
    let pdf = dir.path().join("in.pdf");
    fs::write(&pdf, "x").unwrap();
    let crate::Stage::New(staging) = lib.stage(&pdf).unwrap() else {
        panic!()
    };
    let articles = [article("A1-x", "X", &["w"])];
    Connection::open(lib.root().join("library.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE trap (r INTEGER REFERENCES issues(id) DEFERRABLE INITIALLY DEFERRED);
             CREATE TRIGGER boom AFTER INSERT ON issues BEGIN INSERT INTO trap VALUES (-1); END;",
        )
        .unwrap();
    let reused = std::cell::RefCell::new(None);
    let calls = std::cell::Cell::new(0);
    let flaky = |a: &Path, b: &Path| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            return fs::rename(a, b);
        }
        // 移回时，原暂存路径已经被别人占用
        fs::create_dir_all(b)?;
        fs::write(b.join("别人的文件.txt"), "重要")?;
        *reused.borrow_mut() = Some(b.to_path_buf());
        Err(io::Error::other("拒绝移动"))
    };
    let err = lib
        .commit_with(staging, &manifest(DATE, &articles), &articles, &flaky)
        .unwrap_err();
    let Error::RollbackFailed { path, .. } = err else {
        panic!("{err:?}")
    };
    let reused = reused.borrow().clone().unwrap();
    assert!(
        reused.join("别人的文件.txt").exists(),
        "复用暂存路径的目录被删了"
    );
    assert!(
        Path::new(&path).join("原版.pdf").exists(),
        "最终位置的原件应保留"
    );
}
