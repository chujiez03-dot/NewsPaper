//! 启动后在后台做的两件小事：清除回收站里放满 30 天的内容；距上次备份满 7 天就备份一次。
//!
//! 失败不弹窗、不影响启动，下次启动再试。备份只含 library.db 的快照和笔记，保留最近 8 份
//! （见 duibao-library 的 backup）。备份期间持有资料库的锁，数据库很小，通常不到一秒。

use crate::export::saved_folder;
use crate::{AppState, lock};
use duibao_library::{Library, purge_trash};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use time::OffsetDateTime;

/// 等界面先起来、第一批读取做完再开始。
const DELAY: Duration = Duration::from_secs(10);

/// 字段只有测试读：失败不弹窗，也没有日志。
#[derive(Debug)]
#[allow(dead_code)]
pub(crate) struct Outcome {
    /// 清除了几个回收站文件夹
    pub purged: Result<usize, String>,
    /// 新备份的位置；没到期是 None
    pub backup: Result<Option<PathBuf>, String>,
}

/// 做一遍。不 panic、不往外传错误，结果只给测试和日志看。
pub(crate) fn run(library: &Mutex<Library>, now: OffsetDateTime) -> Outcome {
    let root = lock(library).root().to_path_buf();
    // 回收站里的内容不在数据库里，清除不需要锁，也碰不到正在导入的 `.导入中/`
    let purged = purge_trash(&root, now).map_err(|e| e.to_string());
    let backup = {
        let lib = lock(library);
        let notes = saved_folder(&lib).ok().flatten();
        lib.backup_if_due(notes.as_deref()).map_err(|e| e.to_string())
    };
    Outcome { purged, backup }
}

/// 启动时调用一次。
pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("maintenance".into())
        .spawn(move || {
            std::thread::sleep(DELAY);
            let state = app.state::<AppState>();
            if let Ok(library) = &state.library {
                let _ = run(library, OffsetDateTime::now_utc());
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use time::Duration as Span;

    fn library() -> (tempfile::TempDir, Mutex<Library>) {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path().join("库")).unwrap();
        (dir, Mutex::new(lib))
    }

    fn backups(lib: &Mutex<Library>) -> usize {
        let dir = lock(lib).root().join("备份");
        fs::read_dir(dir)
            .map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "zip")).count())
            .unwrap_or(0)
    }

    #[test]
    fn a_due_backup_is_made() {
        let (_dir, lib) = library();
        let outcome = run(&lib, OffsetDateTime::now_utc());
        let path = outcome.backup.unwrap().expect("从没备份过，应当备份");
        assert!(path.is_file());
        assert_eq!(backups(&lib), 1);
    }

    #[test]
    fn a_recent_backup_means_no_new_one() {
        let (_dir, lib) = library();
        run(&lib, OffsetDateTime::now_utc()).backup.unwrap();
        let second = run(&lib, OffsetDateTime::now_utc());
        assert_eq!(second.backup.unwrap(), None);
        assert_eq!(backups(&lib), 1);
    }

    #[test]
    fn a_failing_backup_is_reported_not_raised_and_purge_still_runs() {
        let (_dir, lib) = library();
        let root = lock(&lib).root().to_path_buf();
        // 「备份」被一个同名文件占着，创建目录会失败
        fs::write(root.join("备份"), "挡路").unwrap();
        let old = root.join("回收站/旧的一期");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(".删除于"), "0").unwrap();

        let outcome = run(&lib, OffsetDateTime::now_utc());
        assert!(outcome.backup.is_err());
        assert_eq!(outcome.purged.unwrap(), 1);
        assert!(!old.exists());
        // 库本身照常可用
        assert!(lock(&lib).issues().unwrap().is_empty());
    }

    #[test]
    fn trash_younger_than_thirty_days_is_left_alone() {
        let (_dir, lib) = library();
        let root = lock(&lib).root().to_path_buf();
        let young = root.join("回收站/新的一期");
        fs::create_dir_all(&young).unwrap();
        let now = OffsetDateTime::now_utc();
        fs::write(young.join(".删除于"), (now - Span::days(5)).unix_timestamp().to_string()).unwrap();
        assert_eq!(run(&lib, now).purged.unwrap(), 0);
        assert!(young.exists());
    }
}
