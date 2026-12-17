//! 生词本（表 `vocab`、`vocab_contexts`、`vocab_reviews`，版本 1 就有）。
//! 复习间隔由调用方算好传进来，这里只存。

use crate::{Error, Library, Result, now};
use duibao_contracts::annotation::Source;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct VocabWord {
    pub id: i64,
    pub lemma: String,
    pub meaning: Option<String>,
    pub lookup_count: u32,
    pub in_book: bool,
    pub ease: f64,
    pub interval_days: u32,
    pub repetitions: u32,
    pub due_at: Option<String>,
    pub created_at: String,
}

/// 查词时所在的位置。
#[derive(Debug, Clone, Deserialize)]
pub struct NewContext {
    pub article_id: i64,
    pub pid: String,
    /// 按码点计
    pub offset_cp: u32,
    /// 原文里的词形
    pub surface: String,
    pub sentence: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VocabContext {
    pub surface: String,
    pub sentence: String,
    /// 原文章已经不在资料库时两个 id 都为 None
    pub article_id: Option<i64>,
    pub issue_id: Option<i64>,
    /// 现在包含这句话的段落
    pub pid: Option<String>,
    pub source: Source,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VocabItem {
    pub word: VocabWord,
    /// 最近一次加入时的原句
    pub context: Option<VocabContext>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct VocabQuery {
    /// 匹配单词或释义
    #[serde(default)]
    pub keyword: String,
    #[serde(default)]
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct VocabPage {
    /// 符合条件的总数
    pub total: u32,
    /// 现在该复习的词数（不受关键词影响）
    pub due: u32,
    pub items: Vec<VocabItem>,
}

#[derive(Debug, Clone)]
pub struct VocabSchedule {
    pub ease: f64,
    pub interval_days: u32,
    pub repetitions: u32,
    pub due_at: String,
}

const SELECT: &str = "SELECT v.id, v.lemma, v.meaning, v.lookup_count, v.in_book, v.ease,
    v.interval_days, v.repetitions, v.due_at, v.created_at FROM vocab v";

fn word_row(r: &Row) -> rusqlite::Result<VocabWord> {
    Ok(VocabWord {
        id: r.get(0)?,
        lemma: r.get(1)?,
        meaning: r.get(2)?,
        lookup_count: r.get(3)?,
        in_book: r.get(4)?,
        ease: r.get(5)?,
        interval_days: r.get(6)?,
        repetitions: r.get(7)?,
        due_at: r.get(8)?,
        created_at: r.get(9)?,
    })
}

fn checked_lemma(lemma: &str) -> Result<&str> {
    let lemma = lemma.trim();
    if lemma.is_empty() || lemma.chars().count() > 64 {
        return Err(Error::Invalid("单词要 1 到 64 个字母".into()));
    }
    Ok(lemma)
}

/// 按出处找原文章和现在包含这句话的段落。
fn locate(conn: &Connection, c: &mut VocabContext, stored_pid: Option<String>) -> Result<()> {
    let found: Option<(i64, i64)> = conn
        .query_row(
            "SELECT a.id, a.issue_id FROM articles a JOIN issues i ON i.id = a.issue_id
             WHERE a.id = ?1 OR (?1 IS NULL AND i.paper = ?2 AND i.date = ?3 AND a.slug = ?4)",
            params![
                c.article_id,
                c.source.paper,
                c.source.date,
                c.source.article_slug
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    c.article_id = found.map(|f| f.0);
    c.issue_id = found.map(|f| f.1);
    c.pid = match c.article_id {
        None => None,
        Some(id) => conn
            .query_row(
                "SELECT pid FROM paragraphs WHERE article_id = ?1 AND instr(text, ?2) > 0
                 ORDER BY pid = ?3 DESC, position LIMIT 1",
                params![id, c.sentence, stored_pid],
                |r| r.get(0),
            )
            .optional()?,
    };
    Ok(())
}

/// 新的在前；`limit` 为 -1 时全部。
fn contexts_of(conn: &Connection, vocab_id: i64, limit: i64) -> Result<Vec<VocabContext>> {
    let mut stmt = conn.prepare_cached(
        "SELECT surface, sentence, article_id, pid, source, created_at FROM vocab_contexts
         WHERE vocab_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2",
    )?;
    let mut rows = stmt.query(params![vocab_id, limit])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let mut context = VocabContext {
            surface: r.get(0)?,
            sentence: r.get(1)?,
            article_id: r.get(2)?,
            issue_id: None,
            pid: None,
            source: serde_json::from_str(&r.get::<_, String>(4)?)?,
            created_at: r.get(5)?,
        };
        locate(conn, &mut context, r.get(3)?)?;
        out.push(context);
    }
    Ok(out)
}

fn items(
    conn: &Connection,
    sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<Vec<VocabItem>> {
    let mut stmt = conn.prepare(sql)?;
    let words = stmt
        .query_map(args, word_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    words
        .into_iter()
        .map(|word| {
            let context = contexts_of(conn, word.id, 1)?.pop();
            Ok(VocabItem { word, context })
        })
        .collect()
}

impl Library {
    pub fn vocab_word(&self, id: i64) -> Result<VocabWord> {
        self.conn
            .query_row(&format!("{SELECT} WHERE v.id = ?1"), [id], word_row)
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// 记一次查词（不加入生词本），返回累计后的记录。大小写不同算同一个词。
    pub fn record_lookup(&self, lemma: &str, meaning: Option<&str>) -> Result<VocabWord> {
        let lemma = checked_lemma(lemma)?;
        let time = now();
        self.conn.execute(
            "INSERT INTO vocab (lemma, meaning, lookup_count, created_at, updated_at)
             VALUES (?1,?2,1,?3,?3)
             ON CONFLICT(lemma) DO UPDATE SET lookup_count = lookup_count + 1,
               meaning = COALESCE(?2, meaning), updated_at = ?3",
            params![lemma, meaning, time],
        )?;
        Ok(self.conn.query_row(
            &format!("{SELECT} WHERE v.lemma = ?1"),
            [lemma],
            word_row,
        )?)
    }

    /// 加入生词本，新词马上可以复习；以前移出过的词保留复习进度。
    /// 同一个词的同一句话只记一次。返回生词 ID。
    pub fn add_word(
        &mut self,
        lemma: &str,
        meaning: Option<&str>,
        context: Option<&NewContext>,
    ) -> Result<i64> {
        let lemma = checked_lemma(lemma)?;
        let source = context.map(|c| self.source_of(c)).transpose()?;
        let time = now();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO vocab (lemma, meaning, in_book, due_at, created_at, updated_at)
             VALUES (?1,?2,1,?3,?3,?3)
             ON CONFLICT(lemma) DO UPDATE SET in_book = 1, due_at = COALESCE(due_at, ?3),
               meaning = COALESCE(?2, meaning), updated_at = ?3",
            params![lemma, meaning, time],
        )?;
        let id: i64 = tx.query_row("SELECT id FROM vocab WHERE lemma = ?1", [lemma], |r| {
            r.get(0)
        })?;
        if let (Some(c), Some(source)) = (context, source) {
            tx.execute(
                "INSERT INTO vocab_contexts (vocab_id, surface, sentence, article_id, pid,
                   offset_cp, source, created_at)
                 SELECT ?1,?2,?3,?4,?5,?6,?7,?8 WHERE NOT EXISTS
                   (SELECT 1 FROM vocab_contexts WHERE vocab_id = ?1 AND sentence = ?3)",
                params![
                    id,
                    c.surface,
                    c.sentence,
                    c.article_id,
                    c.pid,
                    c.offset_cp,
                    serde_json::to_string(&source)?,
                    time
                ],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    fn source_of(&self, c: &NewContext) -> Result<Source> {
        let record = self.article(c.article_id)?;
        let a = &record.article;
        let paragraph = a
            .paragraphs
            .iter()
            .find(|p| p.id == c.pid)
            .ok_or(Error::NotFound)?;
        let issue = self.issue(record.issue_id)?;
        Ok(Source {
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
        })
    }

    fn set_in_book(&self, id: i64, on: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE vocab SET in_book = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, on, now()],
        )?;
        if n == 0 { Err(Error::NotFound) } else { Ok(()) }
    }

    /// 移出生词本；查词次数、原句和复习进度都留着。
    pub fn remove_word(&self, id: i64) -> Result<()> {
        self.set_in_book(id, false)
    }

    /// 撤销移出。
    pub fn restore_word(&self, id: i64) -> Result<()> {
        self.set_in_book(id, true)
    }

    /// 生词本的一页，新加的在前。
    pub fn vocab_page(&self, q: &VocabQuery) -> Result<VocabPage> {
        let keyword = q
            .keyword
            .trim()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let like = format!("%{keyword}%");
        const WHERE: &str = "WHERE v.in_book AND (v.lemma LIKE ?1 ESCAPE '\\'
            OR IFNULL(v.meaning, '') LIKE ?1 ESCAPE '\\')";
        let total = self.conn.query_row(
            &format!("SELECT COUNT(*) FROM vocab v {WHERE}"),
            [&like],
            |r| r.get(0),
        )?;
        let due = self.conn.query_row(
            "SELECT COUNT(*) FROM vocab WHERE in_book AND due_at <= ?1",
            [now()],
            |r| r.get(0),
        )?;
        let items = items(
            &self.conn,
            &format!("{SELECT} {WHERE} ORDER BY v.created_at DESC, v.id DESC LIMIT ?2 OFFSET ?3"),
            &[&like, &q.limit, &q.offset],
        )?;
        Ok(VocabPage { total, due, items })
    }

    /// 一个词的全部原句，新的在前。
    pub fn vocab_contexts(&self, id: i64) -> Result<Vec<VocabContext>> {
        contexts_of(&self.conn, id, -1)
    }

    /// 到期的生词，拖得最久的在前。
    pub fn due_words(&self, limit: u32) -> Result<Vec<VocabItem>> {
        items(
            &self.conn,
            &format!("{SELECT} WHERE v.in_book AND v.due_at <= ?1 ORDER BY v.due_at, v.id LIMIT ?2"),
            &[&now(), &limit],
        )
    }

    /// 存一次复习结果。`grade` 原样记进复习记录。
    pub fn review_word(&mut self, id: i64, grade: u8, next: &VocabSchedule) -> Result<()> {
        let time = now();
        let tx = self.conn.transaction()?;
        let n = tx.execute(
            "UPDATE vocab SET ease = ?2, interval_days = ?3, repetitions = ?4, due_at = ?5,
               updated_at = ?6 WHERE id = ?1",
            params![
                id,
                next.ease,
                next.interval_days,
                next.repetitions,
                next.due_at,
                time
            ],
        )?;
        if n == 0 {
            return Err(Error::NotFound);
        }
        tx.execute(
            "INSERT INTO vocab_reviews (vocab_id, grade, reviewed_at) VALUES (?1,?2,?3)",
            params![id, grade, time],
        )?;
        tx.commit()?;
        Ok(())
    }
}
