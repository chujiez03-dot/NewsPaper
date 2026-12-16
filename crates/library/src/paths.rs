//! 资料库里的文件夹和文件命名。存进数据库的路径一律相对根目录、用 `/`。

use crate::{Error, Result};
use std::path::{Path, PathBuf};

/// 去掉 Windows 文件名里不允许的字符。
pub(crate) fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .take(100)
        .collect();
    let cleaned = cleaned.trim_matches([' ', '.']);
    if cleaned.is_empty() {
        "未命名".into()
    } else {
        cleaned.to_string()
    }
}

fn paper_name(paper: &str) -> String {
    if paper.contains("Wall Street Journal") || paper == "WSJ" {
        "华尔街日报".into()
    } else {
        safe_name(paper)
    }
}

pub(crate) fn check_date(date: &str) -> Result<()> {
    let ok = date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(format!("日期格式应为 YYYY-MM-DD：{date}")))
    }
}

/// `dir/name`，已存在时加 " (2)"、" (3)"……
pub(crate) fn unused(dir: &Path, name: &str) -> PathBuf {
    let mut path = dir.join(name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{name} ({n})"));
        n += 1;
    }
    path
}

/// 本期文件夹：`报纸/2026/12/2026-12-16 华尔街日报`。
pub(crate) fn issue_folder(root: &Path, date: &str, paper: &str) -> Result<(PathBuf, String)> {
    check_date(date)?;
    let parent = format!("报纸/{}/{}", &date[..4], &date[5..7]);
    let path = unused(
        &root.join(&parent),
        &format!("{date} {}", paper_name(paper)),
    );
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let relative = format!("{parent}/{name}");
    Ok((path, relative))
}
