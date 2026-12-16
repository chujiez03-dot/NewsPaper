//! 每周备份：library.db 和笔记打成一个 zip，保留最近 8 份。

use crate::{Library, Result};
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
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let child = format!("{name}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            add_dir(zip, &entry.path(), &child, options)?;
        } else if entry.file_type()?.is_file() {
            zip.start_file(child, options)?;
            io::copy(&mut File::open(entry.path())?, zip)?;
        }
    }
    Ok(())
}

impl Library {
    fn write_backup(&self, notes: &Path, now: OffsetDateTime) -> Result<PathBuf> {
        let dir = self.root.join(DIR);
        fs::create_dir_all(&dir)?;
        let stamp = now.format(stamp_format()).expect("时间格式");
        let target = dir.join(format!("{PREFIX}{stamp}.zip"));
        let snapshot = dir.join("library.db.tmp");
        let partial = dir.join("backup.zip.tmp");
        let _ = fs::remove_file(&snapshot);

        // VACUUM INTO 得到一致的单文件副本，不受 WAL 影响
        self.conn
            .execute("VACUUM INTO ?1", [snapshot.to_string_lossy()])?;
        let mut zip = ZipWriter::new(File::create(&partial)?);
        let options = SimpleFileOptions::default();
        zip.start_file("library.db", options)?;
        io::copy(&mut File::open(&snapshot)?, &mut zip)?;
        if notes.is_dir() {
            add_dir(&mut zip, notes, "笔记", options)?;
        }
        zip.finish()?;
        fs::remove_file(&snapshot)?;
        fs::rename(&partial, &target)?;

        let all = existing(&dir)?;
        for (old, _) in all.iter().take(all.len().saturating_sub(KEEP)) {
            fs::remove_file(old)?;
        }
        Ok(target)
    }

    /// 立即备份。`notes_dir` 是笔记文件夹（可能在 Obsidian 库里）；None 用库内的 `笔记/`。
    pub fn backup_now(&self, notes_dir: Option<&Path>) -> Result<PathBuf> {
        let default = self.root.join("笔记");
        self.write_backup(notes_dir.unwrap_or(&default), OffsetDateTime::now_utc())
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
