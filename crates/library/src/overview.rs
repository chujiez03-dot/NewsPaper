//! 标注汇总页：分页查询和筛选下拉框的选项。
//!
//! 归属按出处快照（报纸、日期、slug）现查，不靠 `annotations.article_id`：
//! 删掉一期再导入后旧标注没有 ID，但仍应能跳过去。

use crate::{Library, Result};
use duibao_contracts::annotation::{Annotation, Color};
use rusqlite::types::Value;
use rusqlite::{Row, params_from_iter};
use serde::{Deserialize, Serialize};

/// 全部为默认值即「所有没删除的标注」。主题本保存的也是它。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnnotationQuery {
    pub color_id: Option<i64>,
    pub tag: Option<String>,
    /// 期数：`paper` 和 `date` 一起给
    pub paper: Option<String>,
    pub date: Option<String>,
    /// 文章：和 `paper`、`date` 一起给
    pub slug: Option<String>,
    /// 空格分隔的词，全部匹配原文、笔记或文章标题
    pub keyword: String,
    /// true = 只看已删除的
    pub deleted: bool,
    /// true = 只看已失效的划线
    pub unanchored: bool,
    pub offset: u32,
    /// 0 表示 50，最多 200
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnnotationRow {
    pub annotation: Annotation,
    /// 这一期还在资料库里时才有
    pub issue_id: Option<i64>,
    /// 原文章还找得到时才有
    pub article_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnnotationPage {
    /// 符合条件的总数
    pub total: u32,
    pub items: Vec<AnnotationRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IssueOption {
    pub paper: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArticleOption {
    pub paper: String,
    pub date: String,
    pub slug: String,
    pub title: String,
}

/// 下拉框只列标注里实际用到的，已删除的标注也算。
#[derive(Debug, Clone, Serialize)]
pub struct AnnotationFacets {
    /// 包括已经删掉、但还有标注在用的颜色
    pub colors: Vec<Color>,
    pub tags: Vec<String>,
    pub issues: Vec<IssueOption>,
    pub articles: Vec<ArticleOption>,
}

const PAPER: &str = "json_extract(n.source, '$.paper')";
const DATE: &str = "json_extract(n.source, '$.date')";
/// 现在所属文章的 slug，对不上文章时是创建时的
const SLUG: &str = "COALESCE(o.slug, json_extract(n.source, '$.article_slug'))";

fn from() -> String {
    format!(
        "FROM annotations n
         LEFT JOIN articles o ON o.id = n.article_id
         LEFT JOIN issues i ON i.paper = {PAPER} AND i.date = {DATE}
         LEFT JOIN articles t ON n.scope <> 'issue' AND t.issue_id = i.id AND t.slug = {SLUG}"
    )
}

fn like(term: &str) -> String {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn conditions(q: &AnnotationQuery) -> (String, Vec<Value>) {
    let mut sql = String::from(if q.deleted {
        " WHERE n.deleted_at IS NOT NULL"
    } else {
        " WHERE n.deleted_at IS NULL"
    });
    let mut args = Vec::new();
    if q.unanchored {
        sql.push_str(" AND n.scope = 'range' AND n.anchored = 0");
    }
    if let Some(id) = q.color_id {
        sql.push_str(" AND n.color_id = ?");
        args.push(Value::Integer(id));
    }
    let tag = "EXISTS (SELECT 1 FROM annotation_tags x JOIN tags g ON g.id = x.tag_id
                       WHERE x.annotation_id = n.id AND g.name = ?)";
    for (value, clause) in [
        (&q.tag, tag.to_string()),
        (&q.paper, format!("{PAPER} = ?")),
        (&q.date, format!("{DATE} = ?")),
        (&q.slug, format!("{SLUG} = ?")),
    ] {
        if let Some(value) = value {
            sql.push_str(" AND ");
            sql.push_str(&clause);
            args.push(Value::Text(value.clone()));
        }
    }
    for term in q.keyword.split_whitespace() {
        sql.push_str(
            " AND (n.quote LIKE ? ESCAPE '\\' OR n.note_markdown LIKE ? ESCAPE '\\'
                   OR json_extract(n.source, '$.title') LIKE ? ESCAPE '\\')",
        );
        args.extend(std::iter::repeat_n(Value::Text(like(term)), 3));
    }
    (sql, args)
}

impl Library {
    /// 汇总页的一页。新的期在前，期内按版面和段落顺序；已删除的按删除时间倒序。
    pub fn annotation_page(&self, q: &AnnotationQuery) -> Result<AnnotationPage> {
        let (filter, args) = conditions(q);
        let from = from();
        let total = self.conn.query_row(
            &format!("SELECT COUNT(*) {from}{filter}"),
            params_from_iter(args.iter()),
            |r| r.get(0),
        )?;
        let order = if q.deleted {
            "n.deleted_at DESC, n.id".to_string()
        } else {
            format!(
                "{DATE} DESC, t.position, CAST(substr(n.start_pid, 2) AS INTEGER),
                 n.start_offset, n.created_at, n.id"
            )
        };
        let limit = if q.limit == 0 { 50 } else { q.limit.min(200) };
        let mut stmt = self.conn.prepare(&format!(
            "SELECT n.id, i.id, t.id {from}{filter} ORDER BY {order} LIMIT {limit} OFFSET {}",
            q.offset
        ))?;
        let found = stmt
            .query_map(params_from_iter(args.iter()), |r| {
                Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let items = found
            .into_iter()
            .map(|(id, issue_id, article_id)| {
                Ok(AnnotationRow {
                    annotation: self.annotation(&id)?,
                    issue_id,
                    article_id,
                })
            })
            .collect::<Result<_>>()?;
        Ok(AnnotationPage { total, items })
    }

    fn list<T>(&self, sql: &str, row: impl Fn(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn annotation_facets(&self) -> Result<AnnotationFacets> {
        let colors = self.list(
            "SELECT id, name, hex, style, hotkey FROM colors c
             WHERE EXISTS (SELECT 1 FROM annotations WHERE color_id = c.id)
             ORDER BY position, id",
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, String>(3)?,
                    r.get(4)?,
                ))
            },
        )?;
        let colors = colors
            .into_iter()
            .map(|(id, name, hex, style, hotkey)| {
                Ok(Color {
                    id,
                    name,
                    hex,
                    style: crate::enum_from(style)?,
                    hotkey,
                })
            })
            .collect::<Result<_>>()?;
        let tags = self.list(
            "SELECT name FROM tags g
             WHERE EXISTS (SELECT 1 FROM annotation_tags WHERE tag_id = g.id) ORDER BY name",
            |r| r.get(0),
        )?;
        let issues = self.list(
            &format!(
                "SELECT DISTINCT {PAPER}, {DATE} FROM annotations n ORDER BY {DATE} DESC, {PAPER}"
            ),
            |r| {
                Ok(IssueOption {
                    paper: r.get(0)?,
                    date: r.get(1)?,
                })
            },
        )?;
        let articles = self.list(
            &format!(
                "SELECT {PAPER}, {DATE}, {SLUG},
                        MAX(COALESCE(o.title, json_extract(n.source, '$.title'), ''))
                 FROM annotations n LEFT JOIN articles o ON o.id = n.article_id
                 WHERE {SLUG} IS NOT NULL AND n.scope <> 'issue'
                 GROUP BY 1, 2, 3 ORDER BY 2 DESC, 4"
            ),
            |r| {
                Ok(ArticleOption {
                    paper: r.get(0)?,
                    date: r.get(1)?,
                    slug: r.get(2)?,
                    title: r.get(3)?,
                })
            },
        )?;
        Ok(AnnotationFacets {
            colors,
            tags,
            issues,
            articles,
        })
    }
}
