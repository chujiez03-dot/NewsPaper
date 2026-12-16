//! 跨期搜索：标题、正文、笔记、标签。

use crate::{Library, Result};
use rusqlite::types::Value;
use rusqlite::{Row, params_from_iter};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchQuery {
    /// 空格分隔的词，全部匹配
    pub text: String,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub section: Option<String>,
    /// 每类最多返回多少条；0 表示 50
    pub limit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HitKind {
    /// 标题或正文
    Article,
    /// 笔记或划线原文
    Note,
    /// 标签名
    Tag,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub kind: HitKind,
    /// 期或文章删除后为 None
    pub issue_id: Option<i64>,
    pub article_id: Option<i64>,
    pub annotation_id: Option<String>,
    pub date: String,
    /// 整期笔记或整期标签时为空
    pub title: String,
    pub section: String,
    pub snippet: String,
}

fn like(term: &str) -> String {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn phrase(term: &str) -> String {
    format!("\"{}\"", term.replace('"', "\"\""))
}

/// 拼日期和版块条件。
fn filters(q: &SearchQuery, date: &str, section: &str, args: &mut Vec<Value>) -> String {
    let mut sql = String::new();
    for (value, clause) in [
        (&q.date_from, format!(" AND {date} >= ?")),
        (&q.date_to, format!(" AND {date} <= ?")),
        (&q.section, format!(" AND {section} = ?")),
    ] {
        if let Some(value) = value {
            sql.push_str(&clause);
            args.push(Value::Text(value.clone()));
        }
    }
    sql
}

fn hit(kind: HitKind) -> impl Fn(&Row) -> rusqlite::Result<SearchHit> {
    move |r| {
        Ok(SearchHit {
            kind,
            issue_id: r.get(0)?,
            article_id: r.get(1)?,
            annotation_id: r.get(2)?,
            date: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
            title: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
            section: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
            snippet: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
        })
    }
}

impl Library {
    fn hits(
        &self,
        kind: HitKind,
        sql: &str,
        args: Vec<Value>,
        out: &mut Vec<SearchHit>,
    ) -> Result<()> {
        let mut stmt = self.conn.prepare(sql)?;
        for row in stmt.query_map(params_from_iter(args), hit(kind))? {
            out.push(row?);
        }
        Ok(())
    }

    /// 结果依次是文章（按相关度）、笔记、标签（后两类日期倒序）。
    pub fn search(&self, q: &SearchQuery) -> Result<Vec<SearchHit>> {
        let terms: Vec<&str> = q.text.split_whitespace().collect();
        let mut out = Vec::new();
        if terms.is_empty() {
            return Ok(out);
        }
        let limit = if q.limit == 0 { 50 } else { q.limit };

        // 正文和标题
        let matched = terms
            .iter()
            .map(|t| phrase(t))
            .collect::<Vec<_>>()
            .join(" ");
        let mut args = vec![Value::Text(matched.clone())];
        let where_ = filters(q, "i.date", "a.section", &mut args);
        let sql = format!(
            "SELECT a.issue_id, a.id, NULL, i.date, a.title, a.section,
                    snippet(articles_fts, -1, '', '', '…', 16)
             FROM articles_fts JOIN articles a ON a.id = articles_fts.rowid
             JOIN issues i ON i.id = a.issue_id
             WHERE articles_fts MATCH ?{where_} ORDER BY articles_fts.rank LIMIT {limit}"
        );
        self.hits(HitKind::Article, &sql, args, &mut out)?;

        // 笔记：trigram 索引查不了不足 3 个字的词（常见于中文），这时用 LIKE
        let mut args = Vec::new();
        let text_clause = if terms.iter().all(|t| t.chars().count() >= 3) {
            args.push(Value::Text(matched));
            "notes_fts MATCH ?".to_string()
        } else {
            let one = "(COALESCE(notes_fts.note,'') LIKE ? ESCAPE '\\' \
                        OR COALESCE(notes_fts.quote,'') LIKE ? ESCAPE '\\')";
            for t in &terms {
                args.push(Value::Text(like(t)));
                args.push(Value::Text(like(t)));
            }
            vec![one; terms.len()].join(" AND ")
        };
        // 出处从快照里取，删掉期以后仍能按日期和版块筛
        let date = "json_extract(n.source, '$.date')";
        let section = "json_extract(n.source, '$.section')";
        let where_ = filters(q, date, section, &mut args);
        let sql = format!(
            "SELECT n.issue_id, n.article_id, n.id, {date},
                    json_extract(n.source, '$.title'), {section},
                    COALESCE(NULLIF(n.note_markdown, ''), n.quote)
             FROM notes_fts JOIN annotations n ON n.id = notes_fts.annotation_id
             WHERE {text_clause} AND n.deleted_at IS NULL{where_}
             ORDER BY {date} DESC, n.created_at DESC LIMIT {limit}"
        );
        self.hits(HitKind::Note, &sql, args, &mut out)?;

        // 标签：名字包含所有词；分别挂在文章、标注、整期上
        let tag_clause = vec!["t.name LIKE ? ESCAPE '\\'"; terms.len()].join(" AND ");
        let tag_args = || {
            terms
                .iter()
                .map(|t| Value::Text(like(t)))
                .collect::<Vec<_>>()
        };

        let mut args = tag_args();
        let where_ = filters(q, "i.date", "a.section", &mut args);
        let sql = format!(
            "SELECT a.issue_id, a.id, NULL, i.date, a.title, a.section, t.name
             FROM tags t JOIN article_tags x ON x.tag_id = t.id
             JOIN articles a ON a.id = x.article_id JOIN issues i ON i.id = a.issue_id
             WHERE {tag_clause}{where_} ORDER BY i.date DESC, a.position LIMIT {limit}"
        );
        self.hits(HitKind::Tag, &sql, args, &mut out)?;

        let mut args = tag_args();
        let where_ = filters(q, date, section, &mut args);
        let sql = format!(
            "SELECT n.issue_id, n.article_id, n.id, {date},
                    json_extract(n.source, '$.title'), {section}, t.name
             FROM tags t JOIN annotation_tags x ON x.tag_id = t.id
             JOIN annotations n ON n.id = x.annotation_id
             WHERE {tag_clause} AND n.deleted_at IS NULL{where_}
             ORDER BY {date} DESC, n.created_at DESC LIMIT {limit}"
        );
        self.hits(HitKind::Tag, &sql, args, &mut out)?;

        if q.section.is_none() {
            let mut args = tag_args();
            let where_ = filters(q, "i.date", "''", &mut args);
            let sql = format!(
                "SELECT i.id, NULL, NULL, i.date, NULL, NULL, t.name
                 FROM tags t JOIN issue_tags x ON x.tag_id = t.id JOIN issues i ON i.id = x.issue_id
                 WHERE {tag_clause}{where_} ORDER BY i.date DESC LIMIT {limit}"
            );
            self.hits(HitKind::Tag, &sql, args, &mut out)?;
        }
        Ok(out)
    }
}
