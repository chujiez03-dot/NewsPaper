//! 每周备份：library.db 和笔记打成一个 zip，保留最近 8 份。

use crate::{Error, Library, Result};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use time::macros::format_description;
use time::{Duration, OffsetDateTime, PrimitiveDateTime};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const DIR: &str = "备份";
const PREFIX: &str = "读报备份-";
const KEEP: usize = 8;

fn stamp_format() -> &'static [time::format_description::BorrowedFormatItem<'static>] {
    format_description!("[year][month][day]-[hour][minute][second]")
}

/// 备份目录里已有的备份，旧的在前（文件名里带时间，按名字排序即可）。
fn existing(dir: &Path) -> Result<Vec<(PathBuf, OffsetDateTime)>> {
    let mut out = Vec::new();
    if !dir.exists() {
        return Ok(out);
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let time = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix(PREFIX)?.strip_suffix(".zip"))
            .and_then(|s| PrimitiveDateTime::parse(s, stamp_format()).ok());
        if let Some(time) = time {
            out.push((path, time.assume_utc()));
        }
    }
    out.sort();
    Ok(out)
}

fn add_dir(
    zip: &mut ZipWriter<File>,
    dir: &Path,
    name: &str,
    options: SimpleFileOptions,
    skip: &Path,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        // 备份输出目录不打进备份（即使以某种方式出现在笔记文件夹里）
        if fs::canonicalize(entry.path()).is_ok_and(|p| p == skip) {
            continue;
        }
        let child = format!("{name}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            add_dir(zip, &entry.path(), &child, options, skip)?;
        } else if entry.file_type()?.is_file() {
            zip.start_file(child, options)?;
            io::copy(&mut File::open(entry.path())?, zip)?;
        }
    }
    Ok(())
}

/// 核对用户指定的笔记文件夹：必须能访问，且不能包含资料库根目录或备份输出目录，
/// 也不能在备份输出目录里面。返回备份输出目录的实际路径。
fn check_notes(notes: &Path, root: &Path) -> Result<PathBuf> {
    let unusable =
        |e: io::Error| Error::Invalid(format!("笔记文件夹不可用（{}）：{e}", notes.display()));
    let actual = fs::canonicalize(notes).map_err(unusable)?;
    if !actual.is_dir() {
        return Err(Error::Invalid(format!(
            "笔记路径不是文件夹：{}",
            notes.display()
        )));
    }
    // 能认出路径不等于能读：顶层列不出来就在写任何文件之前拒绝
    fs::read_dir(&actual).map_err(unusable)?;
    let root = fs::canonicalize(root)?;
    let backups = root.join(DIR);
    if root.starts_with(&actual) || actual.starts_with(&backups) {
        return Err(Error::Invalid(format!(
            "笔记文件夹不能包含资料库或备份文件夹，也不能在备份文件夹里：{}",
            notes.display()
        )));
    }
    Ok(backups)
}

impl Library {
    fn write_backup(&self, notes: Option<&Path>, now: OffsetDateTime) -> Result<PathBuf> {
        // 先核对，再写任何文件：核对不过不能留下半成品，也不能淘汰旧备份
        let default = self.root.join("笔记");
        fs::create_dir_all(self.root.join(DIR))?;
        // 默认的和用户指定的笔记文件夹走同一套核对；只有默认文件夹确实不存在才跳过笔记。
        // 链接断了、读不了属性，都不算「不存在」。
        let (notes, skip) = match notes {
            Some(notes) => (Some(notes), check_notes(notes, &self.root)?),
            None => match crate::trash::marker_present(&default) {
                Ok(false) => (None, fs::canonicalize(self.root.join(DIR))?),
                Ok(true) => (Some(default.as_path()), check_notes(&default, &self.root)?),
                Err(e) => {
                    return Err(Error::Invalid(format!(
                        "笔记文件夹不可用（{}）：{e}",
                        default.display()
                    )));
                }
            },
        };
        let dir = self.root.join(DIR);
        let stamp = now.format(stamp_format()).expect("时间格式");
        let target = dir.join(format!("{PREFIX}{stamp}.zip"));
        let snapshot = dir.join("library.db.tmp");
        let partial = dir.join("backup.zip.tmp");
        let _ = fs::remove_file(&snapshot);

        // 打包中途出错，清掉自己留下的临时文件；旧备份原样保留
        let built = (|| -> Result<()> {
            // VACUUM INTO 得到一致的单文件副本，不受 WAL 影响
            self.conn
                .execute("VACUUM INTO ?1", [snapshot.to_string_lossy()])?;
            let mut zip = ZipWriter::new(File::create(&partial)?);
            let options = SimpleFileOptions::default();
            zip.start_file("library.db", options)?;
            io::copy(&mut File::open(&snapshot)?, &mut zip)?;
            if let Some(notes) = notes {
                add_dir(&mut zip, notes, "笔记", options, &skip)?;
            }
            zip.finish()?;
            fs::remove_file(&snapshot)?;
            fs::rename(&partial, &target)?;
            Ok(())
        })();
        if let Err(e) = built {
            let _ = fs::remove_file(&snapshot);
            let _ = fs::remove_file(&partial);
            return Err(e);
        }

        let all = existing(&dir)?;
        for (old, _) in all.iter().take(all.len().saturating_sub(KEEP)) {
            fs::remove_file(old)?;
        }
        Ok(target)
    }

    /// 立即备份。`notes_dir` 是笔记文件夹（可能在 Obsidian 库里）；None 用库内的 `笔记/`。
    pub fn backup_now(&self, notes_dir: Option<&Path>) -> Result<PathBuf> {
        self.write_backup(notes_dir, OffsetDateTime::now_utc())
    }

    /// 距上次备份满 7 天（或从没备份过）才备份。
    pub fn backup_if_due(&self, notes_dir: Option<&Path>) -> Result<Option<PathBuf>> {
        let last = existing(&self.root.join(DIR))?.pop();
        match last {
            Some((_, time)) if OffsetDateTime::now_utc() - time < Duration::days(7) => Ok(None),
            _ => self.backup_now(notes_dir).map(Some),
        }
    }
}
