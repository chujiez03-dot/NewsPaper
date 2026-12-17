//! 回收站：删除一期时整个文件夹移进 `回收站/`，超过保留天数后自动清除。
//!
//! 清除只碰 `回收站/` 里的内容，不碰 `.导入中/`、`报纸/` 和数据库，所以和导入互不影响，
//! 也不需要资料库的锁。

use crate::Result;
use crate::import::TRASH_DIR;
use std::fs;
use std::path::Path;
use time::{Duration, OffsetDateTime};

/// 回收站里的内容保留多少天。
pub const TRASH_KEEP_DAYS: i64 = 30;

/// 记录「移进回收站的时间」的文件，放在被删文件夹里；内容是 Unix 秒数。
/// 文件夹的修改时间是导入时的，不能用来算在回收站里放了多久。
pub(crate) const STAMP_FILE: &str = ".删除于";

pub(crate) fn write_stamp(folder: &Path, now: OffsetDateTime) {
    let _ = fs::write(folder.join(STAMP_FILE), now.unix_timestamp().to_string());
}

/// 删除已开始、数据库还没确认提交时放在文件夹里的标记；内容是原来的相对位置。
/// 带这个标记的文件夹，回收站一律不碰。
pub(crate) const PENDING_FILE: &str = ".删除待确认";

pub(crate) fn write_pending(folder: &Path, original: &str) -> Result<()> {
    fs::write(folder.join(PENDING_FILE), original)?;
    Ok(())
}

pub(crate) fn clear_pending(folder: &Path) {
    let _ = fs::remove_file(folder.join(PENDING_FILE));
}

/// 重启时核对上次没走完的删除：数据库里这一期还在就移回原处，已经不在就补上时间记录。
pub(crate) fn recover_pending(root: &Path, conn: &rusqlite::Connection) {
    let Ok(entries) = fs::read_dir(root.join(TRASH_DIR)) else {
        return;
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        let Ok(original) = fs::read_to_string(folder.join(PENDING_FILE)) else {
            continue;
        };
        let original = original.trim();
        let alive = conn
            .query_row(
                "SELECT COUNT(*) FROM issues WHERE folder = ?1",
                [original],
                |r| r.get::<_, i64>(0),
            )
            .map_or(true, |n| n > 0);
        if !alive {
            clear_pending(&folder);
            write_stamp(&folder, OffsetDateTime::now_utc());
            continue;
        }
        let back = root.join(original);
        if !back.exists() && fs::rename(&folder, &back).is_ok() {
            clear_pending(&back);
        }
    }
}

fn read_stamp(folder: &Path) -> Option<i64> {
    fs::read_to_string(folder.join(STAMP_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// 去掉文件夹里所有文件的只读属性（原版 PDF 入库后是只读的）。
pub(crate) fn clear_readonly(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            clear_readonly(&path);
        } else if let Ok(meta) = fs::metadata(&path) {
            let mut permissions = meta.permissions();
            if permissions.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                permissions.set_readonly(false);
                let _ = fs::set_permissions(&path, permissions);
            }
        }
    }
}

/// 清除 `root/回收站/` 里放满 [`TRASH_KEEP_DAYS`] 天的文件夹，返回清除了几个。
///
/// 没有时间记录的（别的版本或手工放进去的）一律保留不动，只在日志里报告。
/// 单个文件夹删不掉（被占用等）就跳过，下次启动再试。
pub fn purge_trash(root: &Path, now: OffsetDateTime) -> Result<usize> {
    let trash = root.join(TRASH_DIR);
    let entries = match fs::read_dir(&trash) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.into()),
    };
    let limit = Duration::days(TRASH_KEEP_DAYS).whole_seconds();
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if path.join(PENDING_FILE).exists() {
            continue;
        }
        // 没有我们自己的时间记录的是来历不明的目录（手工放入等），保留不动
        let Some(since) = read_stamp(&path) else {
            eprintln!("回收站里有没有时间记录的文件夹，已保留：{}", path.display());
            continue;
        };
        if now.unix_timestamp() - since < limit {
            continue;
        }
        clear_readonly(&path);
        if fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}
