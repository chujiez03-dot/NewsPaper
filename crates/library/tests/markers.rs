//! 回收站里的标记文件：格式异常、写入失败、权限异常时一律保留现场。

mod common;

use common::*;
use duibao_library::{Library, TRASH_KEEP_DAYS, purge_trash};
use std::fs;
use std::path::Path;
use time::{Duration, OffsetDateTime};

const PENDING: &str = ".删除待确认";
const STAMP: &str = ".删除于";
const MAGIC: &str = "duibao-delete-pending-v1";

fn later(days: i64) -> OffsetDateTime {
    OffsetDateTime::now_utc() + Duration::days(days)
}

fn reopen(lib: Library) -> Library {
    let root = lib.root().to_path_buf();
    drop(lib);
    Library::open(root).unwrap()
}

fn stranger(lib: &Library, pending: &str) -> std::path::PathBuf {
    let folder = lib.root().join("回收站/来历不明");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.txt"), "x").unwrap();
    fs::write(folder.join(PENDING), pending).unwrap();
    folder
}

fn untouched(folder: &Path, pending: &str, why: &str) {
    assert!(folder.join("a.txt").exists(), "{why}：目录被动了");
    assert_eq!(
        fs::read_to_string(folder.join(PENDING)).unwrap(),
        pending,
        "{why}：待确认标记被改了"
    );
    assert!(!folder.join(STAMP).exists(), "{why}：不能给它补时间记录");
}

#[test]
fn malformed_pending_markers_keep_the_folder_and_never_start_a_countdown() {
    let cases = [
        ("", "空"),
        ("报纸/2026/12/某期", "旧格式，只有路径"),
        (&format!("{MAGIC}\n"), "截断"),
        (&format!("{MAGIC}\n报纸/2026/12/某期"), "缺时间"),
        (&format!("{MAGIC}\n../../外面\n1000\n"), "上级跳转"),
        (&format!("{MAGIC}\nC:\\Windows\n1000\n"), "盘符"),
        (&format!("{MAGIC}\n\\\\服务器\\共享\n1000\n"), "UNC"),
        (&format!("{MAGIC}\n/etc\n1000\n"), "绝对路径"),
        (&format!("{MAGIC}\n别的目录/某期\n1000\n"), "不在报纸目录下"),
        (
            &format!("{MAGIC}\n报纸/2026/12/某期\n不是数字\n"),
            "时间不是数字",
        ),
        ("乱七八糟 \u{0}\u{1}", "乱码"),
    ];
    for (content, why) in cases {
        let (_dir, lib) = open();
        let folder = stranger(&lib, content);
        let lib = reopen(lib);
        untouched(&folder, content, why);
        for days in [0, TRASH_KEEP_DAYS + 1, 3 * TRASH_KEEP_DAYS] {
            purge_trash(lib.root(), later(days)).unwrap();
            untouched(&folder, content, why);
        }
    }
}

#[test]
fn a_valid_marker_without_a_database_row_resumes_with_the_original_time() {
    let (_dir, lib) = open();
    let content = format!("{MAGIC}\n报纸/2026/12/已删的期\n1000\n");
    let folder = stranger(&lib, &content);
    let lib = reopen(lib);
    assert!(!folder.join(PENDING).exists());
    assert_eq!(
        fs::read_to_string(folder.join(STAMP)).unwrap().trim(),
        "1000"
    );
    // 时间沿用同一次删除的，已经满 30 天，可以清理
    assert_eq!(purge_trash(lib.root(), later(0)).unwrap(), 1);
}

#[test]
fn a_stamp_that_cannot_be_written_keeps_the_pending_marker_and_the_folder() {
    let (dir, mut lib) = open();
    let articles = [article("A1-x", "X", &["w"])];
    let id = import(&dir, &mut lib, "pdf", DATE, &articles);
    // 目录里留着一个过期很久的旧时间，而且是只读的：新时间写不进去
    let issue = lib.issue_dir(id).unwrap();
    let old = issue.join(STAMP);
    fs::write(&old, "1000").unwrap();
    let mut p = fs::metadata(&old).unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(&old, p).unwrap();

    lib.delete_issue(id).unwrap();
    let trashed = lib.trash_dir().join(issue.file_name().unwrap());
    assert!(
        trashed.join(PENDING).exists(),
        "新时间没写成，待确认标记必须留着"
    );
    for days in [0, TRASH_KEEP_DAYS + 1, 3 * TRASH_KEEP_DAYS] {
        purge_trash(lib.root(), later(days)).unwrap();
        assert!(
            trashed.join("原版.pdf").exists(),
            "第 {days} 天后原件被清掉了"
        );
    }
}

#[test]
fn a_normal_delete_ends_with_only_the_stamp() {
    let (dir, mut lib) = open();
    let id = import(&dir, &mut lib, "pdf", DATE, &[article("A1-x", "X", &["w"])]);
    let issue = lib.issue_dir(id).unwrap();
    lib.delete_issue(id).unwrap();
    let trashed = lib.trash_dir().join(issue.file_name().unwrap());
    assert!(!trashed.join(PENDING).exists());
    let t: i64 = fs::read_to_string(trashed.join(STAMP))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!((OffsetDateTime::now_utc().unix_timestamp() - t).abs() < 60);
    assert!(!trashed.join(".删除于.tmp").exists());
}
