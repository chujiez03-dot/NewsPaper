//! 回收站：删除一期时整个文件夹移进 `回收站/`，超过保留天数后自动清除。
//!
//! 清除只碰 `回收站/` 里的内容，不碰 `.导入中/`、`报纸/` 和数据库，所以和导入互不影响，
//! 也不需要资料库的锁。
//!
//! 文件夹里有两种标记：
//! - `.删除待确认`：删除已开始、数据库还没确认提交。内容见 [`write_pending`]。带它的文件夹一律不清理。
//! - `.删除于`：确认删除之后的时间记录（Unix 秒数）。只有带它、格式正确、放满 30 天的才清理。
//!
//! 任何标记读不出来、格式不对、路径不在资料库内，都保留现场，只在日志里报告。

use crate::Result;
use crate::import::TRASH_DIR;
use std::fs;
use std::io;
use std::path::{Component, Path};
use time::{Duration, OffsetDateTime};

/// 回收站里的内容保留多少天。
pub const TRASH_KEEP_DAYS: i64 = 30;

/// 记录「移进回收站的时间」的文件，放在被删文件夹里；内容是 Unix 秒数。
/// 文件夹的修改时间是导入时的，不能用来算在回收站里放了多久。
pub(crate) const STAMP_FILE: &str = ".删除于";
const STAMP_TMP: &str = ".删除于.tmp";

/// 写时间记录：先写临时文件，再原子替换，最后读回确认生效。
pub(crate) fn write_stamp(folder: &Path, unix: i64) -> io::Result<()> {
    let tmp = folder.join(STAMP_TMP);
    let result = fs::write(&tmp, unix.to_string())
        .and_then(|()| fs::rename(&tmp, folder.join(STAMP_FILE)))
        .and_then(|()| match read_stamp(folder) {
            Some(read) if read == unix => Ok(()),
            _ => Err(io::Error::other("时间记录写入后读不回来")),
        });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// 删除已开始、数据库还没确认提交时放在文件夹里的标记。带这个标记的文件夹，回收站一律不碰。
pub(crate) const PENDING_FILE: &str = ".删除待确认";
const PENDING_MAGIC: &str = "duibao-delete-pending-v1";

/// 标记内容三行：格式名、原来的相对位置、这次删除的时间（Unix 秒数）。
pub(crate) fn write_pending(folder: &Path, original: &str, unix: i64) -> Result<()> {
    fs::write(
        folder.join(PENDING_FILE),
        format!("{PENDING_MAGIC}\n{original}\n{unix}\n"),
    )?;
    Ok(())
}

pub(crate) fn clear_pending(folder: &Path) {
    let _ = fs::remove_file(folder.join(PENDING_FILE));
}

/// 检查标记本身（不跟随链接）是否存在。只有明确的「不存在」才返回 false；
/// 权限、设备等其他错误一律上报，调用方应当保留目录。
pub(crate) fn marker_present(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// 待确认标记的内容：(原来的相对位置, 删除时间)。格式不符返回 None。
fn parse_pending(text: &str) -> Option<(String, i64)> {
    let mut lines = text.lines();
    if lines.next()? != PENDING_MAGIC {
        return None;
    }
    let original = lines.next()?;
    let unix: i64 = lines.next()?.trim().parse().ok()?;
    if lines.next().is_some() || !within_library(original) || unix <= 0 {
        return None;
    }
    Some((original.to_string(), unix))
}

/// 相对路径，只含普通名字，且在 `报纸/` 之下：不接受绝对路径、盘符、UNC、`..`。
fn within_library(original: &str) -> bool {
    if original.contains('\\') || original.contains(':') {
        return false;
    }
    let mut parts = Path::new(original).components();
    parts.next() == Some(Component::Normal("报纸".as_ref()))
        && parts.clone().next().is_some()
        && parts.all(|c| matches!(c, Component::Normal(_)))
}

/// 重启时核对上次没走完的删除：数据库里这一期还在就移回原处，已经不在就补上时间记录
/// （沿用同一次删除的时间）。标记读不出来、格式不对、数据库查不了，都保留现场。
pub(crate) fn recover_pending(root: &Path, conn: &rusqlite::Connection) {
    let Ok(entries) = fs::read_dir(root.join(TRASH_DIR)) else {
        return;
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        let marker = folder.join(PENDING_FILE);
        match marker_present(&marker) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e) => {
                eprintln!(
                    "回收站：读不了待确认标记，已保留 {}（{e}）",
                    folder.display()
                );
                continue;
            }
        }
        let Some((original, unix)) = fs::read_to_string(&marker)
            .ok()
            .and_then(|text| parse_pending(&text))
        else {
            eprintln!("回收站：待确认标记不可信，已保留 {}", folder.display());
            continue;
        };
        let rows = conn.query_row(
            "SELECT COUNT(*) FROM issues WHERE folder = ?1",
            [&original],
            |r| r.get::<_, i64>(0),
        );
        match rows {
            Err(e) => eprintln!("回收站：数据库查询失败，已保留 {}（{e}）", folder.display()),
            // 数据库里已经没有这一期：删除已经提交，补上时间记录再去掉标记
            Ok(0) => match write_stamp(&folder, unix) {
                Ok(()) => clear_pending(&folder),
                Err(e) => eprintln!(
                    "回收站：补写时间记录失败，已保留 {}（{e}）",
                    folder.display()
                ),
            },
            // 还在：删除没有提交，移回原处
            Ok(_) => {
                let back = root.join(&original);
                if !matches!(marker_present(&back), Ok(false)) {
                    eprintln!("回收站：原位置被占用，已保留 {}", folder.display());
                } else if fs::rename(&folder, &back).is_ok() {
                    clear_pending(&back);
                }
            }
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

/// 删除回收站里的一个文件夹，时间记录留到最后才删：中途失败（被占用等）时返回错误，
/// 时间记录还在，下次清理能接着做。
pub(crate) fn remove_keeping_stamp(dir: &Path) -> io::Result<()> {
    clear_readonly(dir);
    let mut first_error = None;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == STAMP_FILE || entry.file_name() == STAMP_TMP {
            continue;
        }
        let path = entry.path();
        let result = if entry.file_type()?.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(e) = result {
            first_error.get_or_insert(e);
        }
    }
    if let Some(e) = first_error {
        return Err(e);
    }
    for name in [STAMP_TMP, STAMP_FILE] {
        match fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    fs::remove_dir(dir)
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
        match marker_present(&path.join(PENDING_FILE)) {
            Ok(false) => {}
            Ok(true) => continue,
            Err(e) => {
                eprintln!("回收站：读不了待确认标记，已保留 {}（{e}）", path.display());
                continue;
            }
        }
        // 没有我们自己的时间记录的是来历不明的目录（手工放入等），保留不动
        let Some(since) = read_stamp(&path) else {
            eprintln!("回收站里有没有时间记录的文件夹，已保留：{}", path.display());
            continue;
        };
        if now
            .unix_timestamp()
            .checked_sub(since)
            .is_none_or(|age| age < limit)
        {
            continue;
        }
        match remove_keeping_stamp(&path) {
            Ok(()) => removed += 1,
            Err(e) => eprintln!("回收站：没能清理干净，下次再试 {}（{e}）", path.display()),
        }
    }
    Ok(removed)
}
