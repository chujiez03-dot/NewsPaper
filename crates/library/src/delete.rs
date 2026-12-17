//! 删除一期前给界面看的统计，以及「彻底删除」。

use crate::import::TRASH_DIR;
use crate::{Error, Library, Result};
use rusqlite::OptionalExtension;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// 某一期在资料库里有多少读过的、自己留下的东西。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct IssueFootprint {
    /// 读完的文章数
    pub read: u32,
    pub total: u32,
    /// 划线条数（没删除的）
    pub highlights: u32,
    /// 有文字的笔记条数（划线上的、整篇的、整期的都算）
    pub notes: u32,
    pub bookmarks: u32,
    /// 在生词本里、出处是这一期的词数
    pub words: u32,
    /// 这一期的标注最后一次变动（新建、修改、删除都算）的时间，RFC 3339
    pub last_annotation_change: Option<String>,
}

/// 删除的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Removal {
    /// 移进了回收站
    Trashed,
    /// 资料库里的文件已经彻底删除
    Erased,
    /// 已从书架移除，但文件没能彻底删除，留在回收站里（30 天后自动清除）
    KeptInTrash,
}

/// 去掉只读属性后再删，文件夹没了返回 true。
pub(crate) fn erase_folder(path: &Path) -> bool {
    crate::trash::clear_readonly(path);
    fs::remove_dir_all(path).is_ok()
}

impl Library {
    pub fn issue_footprint(&self, issue_id: i64) -> Result<IssueFootprint> {
        let (paper, date): (String, String) = self
            .conn
            .query_row(
                "SELECT paper, date FROM issues WHERE id = ?1",
                [issue_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        // 按出处快照（报纸、日期）认归属，删掉再导入后仍然对得上
        const OWN: &str =
            "json_extract(source, '$.paper') = ?1 AND json_extract(source, '$.date') = ?2";
        let by_issue = |sql: &str| -> Result<u32> {
            Ok(self.conn.query_row(sql, [issue_id], |r| r.get(0))?)
        };
        let by_source = |sql: &str| -> Result<u32> {
            Ok(self.conn.query_row(sql, [&paper, &date], |r| r.get(0))?)
        };
        let total = by_issue("SELECT COUNT(*) FROM articles WHERE issue_id = ?1")?;
        let read = by_issue(
            "SELECT COUNT(*) FROM reading_progress r JOIN articles a ON a.id = r.article_id
             WHERE a.issue_id = ?1 AND r.finished = 1",
        )?;
        let highlights = by_source(&format!(
            "SELECT COUNT(*) FROM annotations
             WHERE scope = 'range' AND deleted_at IS NULL AND {OWN}"
        ))?;
        let notes = by_source(&format!(
            "SELECT COUNT(*) FROM annotations
             WHERE deleted_at IS NULL AND trim(COALESCE(note_markdown, '')) <> '' AND {OWN}"
        ))?;
        let bookmarks = by_source(&format!(
            "SELECT COUNT(*) FROM bookmarks WHERE deleted_at IS NULL AND {OWN}"
        ))?;
        let words = by_source(
            "SELECT COUNT(DISTINCT v.id) FROM vocab v JOIN vocab_contexts c ON c.vocab_id = v.id
             WHERE v.in_book = 1
               AND json_extract(c.source, '$.paper') = ?1 AND json_extract(c.source, '$.date') = ?2",
        )?;
        let last_annotation_change: Option<String> = self.conn.query_row(
            &format!(
                "SELECT MAX(MAX(updated_at, COALESCE(deleted_at, ''))) FROM annotations WHERE {OWN}"
            ),
            [&paper, &date],
            |r| r.get(0),
        )?;
        Ok(IssueFootprint {
            read,
            total,
            highlights,
            notes,
            bookmarks,
            words,
            last_annotation_change,
        })
    }

    /// 删除一期。`erase` 为 true 时连资料库里的文件夹一起彻底删除（不进回收站）。
    /// 标注、书签、生词的文字都留在数据库里；用户当初导入的原文件不受影响。
    pub fn remove_issue(&mut self, issue_id: i64, erase: bool) -> Result<Removal> {
        let trashed = self.move_to_trash(issue_id)?;
        if !erase {
            return Ok(Removal::Trashed);
        }
        Ok(match trashed {
            Some(path) if !erase_folder(&path) => Removal::KeptInTrash,
            _ => Removal::Erased,
        })
    }

    /// 回收站的位置（给界面和测试用）。
    pub fn trash_dir(&self) -> PathBuf {
        self.root.join(TRASH_DIR)
    }
}

/// 解析 RFC 3339；解析不了当作没有。
pub fn parse_time(text: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(text, &Rfc3339).ok()
}
