//! 书签、标签、收藏和稍后读、阅读进度、设置。

use crate::query::{ArticleEntry, ENTRY_SELECT, entry_row};
use crate::{Error, Library, Result, now, paths};
use duibao_contracts::annotation::Source;
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: i64,
    /// 文章删除后为 None，出处看 `source`
    pub article_id: Option<i64>,
    pub pid: String,
    pub name: Option<String>,
    pub source: Source,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    /// 挂在文章、标注、整期上的总数
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flag {
    Starred,
    ReadLater,
}

impl Flag {
    fn column(self) -> &'static str {
        match self {
            Flag::Starred => "starred",
            Flag::ReadLater => "read_later",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    pub article_id: i64,
    pub pid: Option<String>,
    pub fraction: f32,
    pub finished: bool,
    pub total_seconds: u32,
    pub updated_at: String,
}

/// 能挂标签的三种对象。
#[derive(Clone, Copy)]
pub(crate) enum Owner {
    Annotation,
    Article,
    Issue,
}

impl Owner {
    const ALL: [Owner; 3] = [Owner::Annotation, Owner::Article, Owner::Issue];

    fn table(self) -> (&'static str, &'static str) {
        match self {
            Owner::Annotation => ("annotation_tags", "annotation_id"),
            Owner::Article => ("article_tags", "article_id"),
            Owner::Issue => ("issue_tags", "issue_id"),
        }
    }
}

pub(crate) fn tag_names(conn: &Connection, owner: Owner, id: &dyn ToSql) -> Result<Vec<String>> {
    let (table, column) = owner.table();
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT t.name FROM tags t JOIN {table} x ON x.tag_id = t.id
         WHERE x.{column} = ?1 ORDER BY t.name"
    ))?;
    let rows = stmt.query_map([id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn add_tag(conn: &Connection, owner: Owner, id: &dyn ToSql, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(());
    }
    conn.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [name])?;
    let (table, column) = owner.table();
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO {table} ({column}, tag_id)
             SELECT ?1, id FROM tags WHERE name = ?2"
        ),
        params![id, name],
    )?;
    Ok(())
}

pub(crate) fn set_tags(
    conn: &Connection,
    owner: Owner,
    id: &dyn ToSql,
    names: &[String],
) -> Result<()> {
    let (table, column) = owner.table();
    conn.execute(&format!("DELETE FROM {table} WHERE {column} = ?1"), [id])?;
    names.iter().try_for_each(|n| add_tag(conn, owner, id, n))
}

fn move_tag(conn: &Connection, from: i64, into: i64) -> Result<()> {
    if from == into {
        return Ok(());
    }
    for owner in Owner::ALL {
        let (table, _) = owner.table();
        // 两个标签都挂着的对象，剩下的旧记录随 tags 级联删除
        conn.execute(
            &format!("UPDATE OR IGNORE {table} SET tag_id = ?2 WHERE tag_id = ?1"),
            params![from, into],
        )?;
    }
    conn.execute("DELETE FROM tags WHERE id = ?1", [from])?;
    Ok(())
}

fn bookmark_row(r: &Row) -> rusqlite::Result<(Bookmark, String)> {
    let empty = Source {
        paper: String::new(),
        date: String::new(),
        volume: None,
        number: None,
        page_label: None,
        section: None,
        article_slug: None,
        title: None,
        subtitle: None,
        authors: Vec::new(),
        regions: Vec::new(),
    };
    Ok((
        Bookmark {
            id: r.get(0)?,
            article_id: r.get(1)?,
            pid: r.get(2)?,
            name: r.get(3)?,
            source: empty,
            created_at: r.get(5)?,
        },
        r.get(4)?,
    ))
}

fn progress_row(r: &Row) -> rusqlite::Result<Progress> {
    Ok(Progress {
        article_id: r.get(0)?,
        pid: r.get(1)?,
        fraction: r.get::<_, f64>(2)? as f32,
        finished: r.get(3)?,
        total_seconds: r.get(4)?,
        updated_at: r.get(5)?,
    })
}

const PROGRESS_SELECT: &str = "SELECT r.article_id, r.pid, r.fraction, r.finished,
    r.total_seconds, r.updated_at FROM reading_progress r";

impl Library {
    /// 在某段加书签，出处快照由本模块生成。
    pub fn add_bookmark(&self, article_id: i64, pid: &str, name: Option<&str>) -> Result<i64> {
        let record = self.article(article_id)?;
        let paragraph = record
            .article
            .paragraphs
            .iter()
            .find(|p| p.id == pid)
            .ok_or(Error::NotFound)?;
        let issue = self.issue(record.issue_id)?;
        let a = &record.article;
        let source = Source {
            paper: issue.paper,
            date: issue.date,
            volume: issue.volume,
            number: issue.number,
            page_label: Some(a.page_label.clone()),
            section: Some(a.section.clone()),
            article_slug: Some(a.slug.clone()),
            title: Some(a.title.clone()),
            subtitle: a.subtitle.clone(),
            authors: a.authors.clone(),
            regions: paragraph.regions.clone(),
        };
        self.conn.execute(
            "INSERT INTO bookmarks (article_id, pid, name, source, created_at)
             VALUES (?1,?2,?3,?4,?5)",
            params![
                article_id,
                pid,
                name,
                serde_json::to_string(&source)?,
                now()
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// 新的在前。
    pub fn bookmarks(&self) -> Result<Vec<Bookmark>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, article_id, pid, name, source, created_at FROM bookmarks
             WHERE deleted_at IS NULL ORDER BY created_at DESC, id DESC",
        )?;
        let mut out = Vec::new();
        for row in stmt.query_map([], bookmark_row)? {
            let (mut bookmark, source) = row?;
            bookmark.source = serde_json::from_str(&source)?;
            out.push(bookmark);
        }
        Ok(out)
    }

    pub fn delete_bookmark(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE bookmarks SET deleted_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn restore_bookmark(&self, id: i64) -> Result<()> {
        self.conn
            .execute("UPDATE bookmarks SET deleted_at = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    /// 全部标签，按名称排列。
    pub fn tags(&self) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name,
               (SELECT COUNT(*) FROM article_tags WHERE tag_id = t.id)
             + (SELECT COUNT(*) FROM issue_tags WHERE tag_id = t.id)
             + (SELECT COUNT(*) FROM annotation_tags x JOIN annotations n
                  ON n.id = x.annotation_id WHERE x.tag_id = t.id AND n.deleted_at IS NULL)
             FROM tags t ORDER BY t.name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                count: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// 改名；新名字已存在时并入那个标签。
    pub fn rename_tag(&mut self, id: i64, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("标签名为空".into()));
        }
        let tx = self.conn.transaction()?;
        let existing: Option<i64> = tx
            .query_row("SELECT id FROM tags WHERE name = ?1", [name], |r| r.get(0))
            .optional()?;
        match existing {
            Some(other) if other != id => move_tag(&tx, id, other)?,
            _ => {
                tx.execute("UPDATE tags SET name = ?2 WHERE id = ?1", params![id, name])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn merge_tags(&mut self, from: i64, into: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        move_tag(&tx, from, into)?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_tag(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tags WHERE id = ?1", [id])?;
        Ok(())
    }

    /// 给一批标注加上或去掉同一个标签（主题本的手工收录）。返回实际改动的条数。
    pub fn tag_annotations(&mut self, ids: &[String], name: &str, add: bool) -> Result<usize> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("标签名为空".into()));
        }
        let tx = self.conn.transaction()?;
        let time = now();
        let mut changed = 0;
        for id in ids {
            let has: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM annotation_tags x JOIN tags t ON t.id = x.tag_id
                                WHERE x.annotation_id = ?1 AND t.name = ?2)",
                params![id, name],
                |r| r.get(0),
            )?;
            if has == add {
                continue;
            }
            // 顺便确认标注存在
            let n = tx.execute(
                "UPDATE annotations SET updated_at = ?2 WHERE id = ?1",
                params![id, time],
            )?;
            if n == 0 {
                return Err(Error::NotFound);
            }
            if add {
                add_tag(&tx, Owner::Annotation, id, name)?;
            } else {
                tx.execute(
                    "DELETE FROM annotation_tags WHERE annotation_id = ?1
                     AND tag_id = (SELECT id FROM tags WHERE name = ?2)",
                    params![id, name],
                )?;
            }
            changed += 1;
        }
        tx.commit()?;
        Ok(changed)
    }

    pub fn article_tags(&self, article_id: i64) -> Result<Vec<String>> {
        tag_names(&self.conn, Owner::Article, &article_id)
    }

    pub fn set_article_tags(&mut self, article_id: i64, names: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        set_tags(&tx, Owner::Article, &article_id, names)?;
        tx.commit()?;
        Ok(())
    }

    pub fn issue_tags(&self, issue_id: i64) -> Result<Vec<String>> {
        tag_names(&self.conn, Owner::Issue, &issue_id)
    }

    pub fn set_issue_tags(&mut self, issue_id: i64, names: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        set_tags(&tx, Owner::Issue, &issue_id, names)?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_flag(&self, article_id: i64, flag: Flag, on: bool) -> Result<()> {
        let column = flag.column();
        let n = self.conn.execute(
            &format!("UPDATE articles SET {column} = ?2 WHERE id = ?1"),
            params![article_id, on],
        )?;
        if n == 0 { Err(Error::NotFound) } else { Ok(()) }
    }

    /// 打了星或标了稍后读的文章，新的期在前。
    pub fn flagged(&self, flag: Flag) -> Result<Vec<ArticleEntry>> {
        let column = flag.column();
        let sql = format!("{ENTRY_SELECT} WHERE a.{column} ORDER BY i.date DESC, a.position");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], entry_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// 记录读到哪里。读完过的文章回头再看，仍算读完。
    pub fn save_progress(
        &self,
        article_id: i64,
        pid: Option<&str>,
        fraction: f32,
        finished: bool,
    ) -> Result<()> {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.conn.execute(
            "INSERT INTO reading_progress (article_id, pid, fraction, finished, updated_at)
             VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(article_id) DO UPDATE SET pid=?2, fraction=?3,
               finished=MAX(finished, ?4), updated_at=?5",
            params![article_id, pid, f64::from(fraction), finished, now()],
        )?;
        Ok(())
    }

    /// `day` 是本地日期 `YYYY-MM-DD`，由调用方给。
    pub fn add_reading_time(&mut self, article_id: i64, day: &str, seconds: u32) -> Result<()> {
        paths::check_date(day)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO reading_progress (article_id, total_seconds, updated_at)
             VALUES (?1,?2,?3)
             ON CONFLICT(article_id) DO UPDATE SET total_seconds = total_seconds + ?2,
               updated_at = ?3",
            params![article_id, seconds, now()],
        )?;
        let n = tx.execute(
            "UPDATE reading_log SET seconds = seconds + ?3 WHERE day = ?1 AND article_id = ?2",
            params![day, article_id, seconds],
        )?;
        if n == 0 {
            tx.execute(
                "INSERT INTO reading_log (day, article_id, seconds) VALUES (?1,?2,?3)",
                params![day, article_id, seconds],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn progress(&self, article_id: i64) -> Result<Option<Progress>> {
        Ok(self
            .conn
            .query_row(
                &format!("{PROGRESS_SELECT} WHERE r.article_id = ?1"),
                [article_id],
                progress_row,
            )
            .optional()?)
    }

    /// 「继续阅读」：最近读过的一篇。给了 `issue_id` 就只在这一期里找。
    pub fn last_read(&self, issue_id: Option<i64>) -> Result<Option<Progress>> {
        Ok(self
            .conn
            .query_row(
                &format!(
                    "{PROGRESS_SELECT} JOIN articles a ON a.id = r.article_id
                     WHERE ?1 IS NULL OR a.issue_id = ?1
                     ORDER BY r.updated_at DESC, r.rowid DESC LIMIT 1"
                ),
                [issue_id],
                progress_row,
            )
            .optional()?)
    }

    /// 全局设置。AI key 不要存这里（用 Windows 凭据管理器）。
    pub fn setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        self.json_value("SELECT value FROM settings WHERE key = ?1", &[&key])
    }

    /// `Null` 表示删掉这一项。
    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        if value.is_null() {
            self.conn
                .execute("DELETE FROM settings WHERE key = ?1", [key])?;
        } else {
            self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1,?2)
                 ON CONFLICT(key) DO UPDATE SET value = ?2",
                params![key, value.to_string()],
            )?;
        }
        Ok(())
    }

    /// 单期设置，覆盖同名的全局设置由调用方决定。
    pub fn issue_setting(&self, issue_id: i64, key: &str) -> Result<Option<serde_json::Value>> {
        self.json_value(
            "SELECT value FROM issue_settings WHERE issue_id = ?1 AND key = ?2",
            &[&issue_id, &key],
        )
    }

    pub fn set_issue_setting(
        &self,
        issue_id: i64,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<()> {
        if value.is_null() {
            self.conn.execute(
                "DELETE FROM issue_settings WHERE issue_id = ?1 AND key = ?2",
                params![issue_id, key],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO issue_settings (issue_id, key, value) VALUES (?1,?2,?3)
                 ON CONFLICT(issue_id, key) DO UPDATE SET value = ?3",
                params![issue_id, key, value.to_string()],
            )?;
        }
        Ok(())
    }

    fn json_value(&self, sql: &str, args: &[&dyn ToSql]) -> Result<Option<serde_json::Value>> {
        let text: Option<String> = self.conn.query_row(sql, args, |r| r.get(0)).optional()?;
        Ok(text.map(|t| serde_json::from_str(&t)).transpose()?)
    }
}
