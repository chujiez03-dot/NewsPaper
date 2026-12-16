//! 书架、本期目录、读文章。

use crate::{Error, Library, Result, enum_from};
use duibao_contracts::SCHEMA_VERSION;
use duibao_contracts::article::{Article, Figure, Paragraph};
use duibao_contracts::issue::PageSummary;
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueSummary {
    pub id: i64,
    pub paper: String,
    pub date: String,
    pub weekend: bool,
    pub volume: Option<String>,
    pub number: Option<String>,
    /// 相对资料库根目录
    pub folder: String,
    /// 头版缩略图，相对资料库根目录
    pub cover: Option<String>,
    pub article_count: u32,
    pub finished_count: u32,
    pub note_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Toc {
    pub issue: IssueSummary,
    pub whats_news: Vec<String>,
    pub sections: Vec<TocSection>,
    /// 路径相对本期文件夹
    pub pages: Vec<PageSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TocSection {
    pub name: String,
    pub articles: Vec<ArticleEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleEntry {
    pub id: i64,
    pub issue_id: i64,
    pub slug: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub page_label: String,
    pub section: String,
    pub word_count: u32,
    pub confidence: f32,
    pub starred: bool,
    pub read_later: bool,
    pub finished: bool,
    pub fraction: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleRecord {
    pub id: i64,
    pub issue_id: i64,
    pub article: Article,
    pub starred: bool,
    pub read_later: bool,
}

const ISSUE_SELECT: &str = "
SELECT i.id, i.paper, i.date, i.weekend, i.volume, i.number, i.folder,
  (SELECT thumbnail_path FROM pages WHERE issue_id = i.id ORDER BY position LIMIT 1),
  (SELECT COUNT(*) FROM articles WHERE issue_id = i.id),
  (SELECT COUNT(*) FROM reading_progress r JOIN articles a ON a.id = r.article_id
     WHERE a.issue_id = i.id AND r.finished),
  (SELECT COUNT(*) FROM annotations WHERE issue_id = i.id AND deleted_at IS NULL
     AND note_markdown IS NOT NULL AND note_markdown <> '')
FROM issues i WHERE i.status = 'ready'";

fn issue_row(r: &Row) -> rusqlite::Result<IssueSummary> {
    let folder: String = r.get(6)?;
    let thumbnail: Option<String> = r.get(7)?;
    Ok(IssueSummary {
        id: r.get(0)?,
        paper: r.get(1)?,
        date: r.get(2)?,
        weekend: r.get(3)?,
        volume: r.get(4)?,
        number: r.get(5)?,
        cover: thumbnail.map(|t| format!("{folder}/{t}")),
        folder,
        article_count: r.get(8)?,
        finished_count: r.get(9)?,
        note_count: r.get(10)?,
    })
}

pub(crate) const ENTRY_SELECT: &str = "
SELECT a.id, a.issue_id, a.slug, a.title, a.subtitle, a.page_label, a.section, a.word_count,
  a.confidence, a.starred, a.read_later, COALESCE(r.finished, 0), COALESCE(r.fraction, 0)
FROM articles a JOIN issues i ON i.id = a.issue_id
LEFT JOIN reading_progress r ON r.article_id = a.id";

pub(crate) fn entry_row(r: &Row) -> rusqlite::Result<ArticleEntry> {
    Ok(ArticleEntry {
        id: r.get(0)?,
        issue_id: r.get(1)?,
        slug: r.get(2)?,
        title: r.get(3)?,
        subtitle: r.get(4)?,
        page_label: r.get(5)?,
        section: r.get(6)?,
        word_count: r.get(7)?,
        confidence: r.get::<_, f64>(8)? as f32,
        starred: r.get(9)?,
        read_later: r.get(10)?,
        finished: r.get(11)?,
        fraction: r.get::<_, f64>(12)? as f32,
    })
}

impl Library {
    /// 书架：日期倒序。
    pub fn issues(&self) -> Result<Vec<IssueSummary>> {
        let sql = format!("{ISSUE_SELECT} ORDER BY i.date DESC, i.paper");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], issue_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn issue(&self, issue_id: i64) -> Result<IssueSummary> {
        let sql = format!("{ISSUE_SELECT} AND i.id = ?1");
        self.conn
            .query_row(&sql, [issue_id], issue_row)
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// 本期文件夹的绝对路径。
    pub fn issue_dir(&self, issue_id: i64) -> Result<PathBuf> {
        let folder: String = self
            .conn
            .query_row("SELECT folder FROM issues WHERE id = ?1", [issue_id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(Error::NotFound)?;
        Ok(self.root.join(folder))
    }

    /// 文章 HTML 的绝对路径。
    pub fn article_html(&self, article_id: i64) -> Result<PathBuf> {
        let path: String = self
            .conn
            .query_row(
                "SELECT html_path FROM articles WHERE id = ?1",
                [article_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        Ok(self.root.join(path))
    }

    /// 本期目录，版块和文章按入库时清单的顺序。
    pub fn toc(&self, issue_id: i64) -> Result<Toc> {
        let issue = self.issue(issue_id)?;
        let whats_news: String = self.conn.query_row(
            "SELECT whats_news FROM issues WHERE id = ?1",
            [issue_id],
            |r| r.get(0),
        )?;

        let sql = format!("{ENTRY_SELECT} WHERE a.issue_id = ?1 ORDER BY a.position");
        let mut stmt = self.conn.prepare(&sql)?;
        let mut sections: Vec<TocSection> = Vec::new();
        for entry in stmt.query_map([issue_id], entry_row)? {
            let entry = entry?;
            match sections.iter_mut().find(|s| s.name == entry.section) {
                Some(s) => s.articles.push(entry),
                None => sections.push(TocSection {
                    name: entry.section.clone(),
                    articles: vec![entry],
                }),
            }
        }

        let mut stmt = self.conn.prepare(
            "SELECT label, kind, thumbnail_path, image_path FROM pages
             WHERE issue_id = ?1 ORDER BY position",
        )?;
        let mut rows = stmt.query([issue_id])?;
        let mut pages = Vec::new();
        while let Some(r) = rows.next()? {
            pages.push(PageSummary {
                label: r.get(0)?,
                kind: enum_from(r.get(1)?)?,
                thumbnail_path: r.get(2)?,
                image_path: r.get(3)?,
            });
        }
        Ok(Toc {
            issue,
            whats_news: serde_json::from_str(&whats_news)?,
            sections,
            pages,
        })
    }

    /// 按永久链接里的日期和 slug 找文章。
    pub fn find_article(&self, date: &str, slug: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT a.id FROM articles a JOIN issues i ON i.id = a.issue_id
                 WHERE i.date = ?1 AND a.slug = ?2",
                params![date, slug],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn paragraphs(&self, article_id: i64) -> Result<Vec<Paragraph>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT pid, kind, text, regions FROM paragraphs
             WHERE article_id = ?1 ORDER BY position",
        )?;
        let mut rows = stmt.query([article_id])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(Paragraph {
                id: r.get(0)?,
                kind: enum_from(r.get(1)?)?,
                text: r.get(2)?,
                regions: serde_json::from_str(&r.get::<_, String>(3)?)?,
            });
        }
        Ok(out)
    }

    fn figures(&self, article_id: i64) -> Result<Vec<Figure>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT fid, kind, is_lead, after_pid, path, width_px, height_px, caption, credit,
                    source
             FROM figures WHERE article_id = ?1 ORDER BY rowid",
        )?;
        let mut rows = stmt.query([article_id])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(Figure {
                id: r.get(0)?,
                kind: enum_from(r.get(1)?)?,
                is_lead: r.get(2)?,
                after_paragraph: r.get(3)?,
                path: r.get(4)?,
                width_px: r.get(5)?,
                height_px: r.get(6)?,
                caption: r.get(7)?,
                credit: r.get(8)?,
                source: serde_json::from_str(&r.get::<_, String>(9)?)?,
            });
        }
        Ok(out)
    }

    pub fn article(&self, article_id: i64) -> Result<ArticleRecord> {
        let (mut record, authors, regions, warnings) = self
            .conn
            .query_row(
                "SELECT a.issue_id, a.slug, i.date, a.page_label, a.section, a.title, a.subtitle,
                        a.authors, a.regions, a.word_count, a.confidence, a.warnings,
                        a.starred, a.read_later
                 FROM articles a JOIN issues i ON i.id = a.issue_id WHERE a.id = ?1",
                [article_id],
                |r| {
                    let record = ArticleRecord {
                        id: article_id,
                        issue_id: r.get(0)?,
                        article: Article {
                            schema_version: SCHEMA_VERSION,
                            slug: r.get(1)?,
                            issue_date: r.get(2)?,
                            page_label: r.get(3)?,
                            section: r.get(4)?,
                            title: r.get(5)?,
                            subtitle: r.get(6)?,
                            authors: Vec::new(),
                            regions: Vec::new(),
                            paragraphs: Vec::new(),
                            figures: Vec::new(),
                            word_count: r.get(9)?,
                            confidence: r.get::<_, f64>(10)? as f32,
                            warnings: Vec::new(),
                        },
                        starred: r.get(12)?,
                        read_later: r.get(13)?,
                    };
                    Ok((
                        record,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                        r.get::<_, String>(11)?,
                    ))
                },
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        record.article.authors = serde_json::from_str(&authors)?;
        record.article.regions = serde_json::from_str(&regions)?;
        record.article.warnings = serde_json::from_str(&warnings)?;
        record.article.paragraphs = self.paragraphs(article_id)?;
        record.article.figures = self.figures(article_id)?;
        Ok(record)
    }
}
