//! 备份：笔记文件夹不可用或与资料库重叠时的处理。

mod common;

use common::*;
use std::fs;

const OLD: [&str; 3] = [
    "读报备份-20200101-000000.zip",
    "读报备份-20200102-000000.zip",
    "读报备份-20200103-000000.zip",
];

fn with_old_backups(lib: &duibao_library::Library) -> std::path::PathBuf {
    let backups = lib.root().join("备份");
    fs::create_dir_all(&backups).unwrap();
    for name in OLD {
        fs::write(backups.join(name), "完整备份").unwrap();
    }
    backups
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn an_unavailable_notes_folder_fails_the_backup_and_keeps_old_ones() {
    let (dir, lib) = open();
    let backups = with_old_backups(&lib);
    // 把保留数量顶满，这样多出一份就会淘汰最旧的
    for day in 4..=8 {
        fs::write(
            backups.join(format!("读报备份-2020010{day}-000000.zip")),
            "x",
        )
        .unwrap();
    }
    let before = names(&backups);
    let gone = dir.path().join("断开的笔记盘/读报");

    assert!(lib.backup_if_due(Some(&gone)).is_err());
    assert!(lib.backup_now(Some(&gone)).is_err());
    assert_eq!(
        names(&backups),
        before,
        "失败的备份不能留下新文件，也不能淘汰旧的"
    );

    // 笔记盘恢复后马上可以重试（周期没有被推进）
    fs::create_dir_all(&gone).unwrap();
    assert!(lib.backup_if_due(Some(&gone)).unwrap().is_some());
}

#[test]
fn a_notes_path_that_is_a_file_is_refused_too() {
    let (dir, lib) = open();
    let backups = with_old_backups(&lib);
    let before = names(&backups);
    let file = dir.path().join("不是文件夹");
    fs::write(&file, "x").unwrap();
    assert!(lib.backup_now(Some(&file)).is_err());
    assert_eq!(names(&backups), before);
}

#[test]
fn no_notes_folder_given_and_none_in_library_is_fine() {
    let (_dir, lib) = open();
    assert!(lib.backup_now(None).is_ok());
}

#[test]
fn notes_folder_overlapping_library_or_backups_is_refused() {
    let (dir, lib) = open();
    let backups = with_old_backups(&lib);
    let before = names(&backups);
    let root = lib.root().to_path_buf();
    let parent = root.parent().unwrap().to_path_buf();
    // 资料库根、它的上级（含大小写写法不同的同一路径）、备份目录本身、备份目录里面
    let inside = backups.join("子目录");
    fs::create_dir_all(&inside).unwrap();
    let upper = std::path::PathBuf::from(root.to_string_lossy().to_uppercase());
    for notes in [
        root,
        parent,
        backups.clone(),
        inside,
        upper,
        dir.path().to_path_buf(),
    ] {
        let err = lib.backup_now(Some(&notes));
        assert!(err.is_err(), "应拒绝：{}", notes.display());
    }
    assert_eq!(
        names(&backups).len(),
        before.len() + 1,
        "只多出刚建的子目录"
    );
    assert!(!names(&backups).iter().any(|n| n.ends_with(".tmp")));
}

#[test]
fn a_notes_folder_inside_the_library_is_still_allowed() {
    let (_dir, lib) = open();
    let notes = lib.root().join("笔记");
    fs::create_dir_all(&notes).unwrap();
    fs::write(notes.join("a.md"), "内容").unwrap();
    assert!(lib.backup_now(Some(&notes)).is_ok());
}
