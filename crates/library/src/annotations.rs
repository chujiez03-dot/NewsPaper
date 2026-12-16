//! 标注和颜色的读写。对象格式见 annotation.schema.json。

use crate::{Error, Library, Result, enum_from, enum_str, marks, now};
use duibao_contracts::SCHEMA_VERSION;
use duibao_contracts::annotation::{Annotation, Color, Position, Target};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::{Deserialize, Serialize};

/// 标注汇总的筛选条件，全部为空即全部（不含已删除的）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnnotationFilter {
    pub issue_id: Option<i64>,
    pub article_id: Option<i64>,
    pub color_id: Option<i64>,
    pub tag: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub section: Option<String>,
    pub author: Option<String>,
    pub include_deleted: bool,
}

const SELECT: &str = "
SELECT n.id, n.scope, n.start_pid, n.start_offset, n.end_pid, n.end_offset, n.quote, n.prefix,
  n.suffix, n.anchored, n.note_markdown, n.source, n.reading_seconds, n.created_at,
  n.updated_at, n.deleted_at, c.id, c.name, c.hex, c.style, c.hotkey, a.slug
FROM annotations n
LEFT JOIN colors c ON c.id = n.color_id
LEFT JOIN articles a ON a.id = n.article_id";

fn permalink(date: &str, slug: Option<&str>, target: &Target) -> String {
    let mut link = format!("duibao://{date}");
    let Some(slug) = slug else { return link };
    link.push('/');
    link.push_str(slug);
    if let Target::Range { start, end, .. } = target {
        let pid = &start.paragraph_id;
        link.push_str(&format!("/{pid}#c{}-", start.offset));
        if end.paragraph_id != *pid {
            link.push_str(&format!("{}:", end.paragraph_id));
        }
        link.push_str(&end.offset.to_string());
    }
    link
}

fn color_row(r: &Row, at: usize) -> Result<Color> {
    Ok(Color {
        id: r.get(at)?,
        name: r.get(at + 1)?,
        hex: r.get(at + 2)?,
        style: enum_from(r.get(at + 3)?)?,
        hotkey: r.get(at + 4)?,
    })
}

fn read(conn: &Connection, r: &Row) -> Result<Annotation> {
    let id: String = r.get(0)?;
    let target = match r.get::<_, String>(1)?.as_str() {
        "range" => Target::Range {
            start: Position {
                paragraph_id: r.get(2)?,
                offset: r.get(3)?,
            },
            end: Position {
                paragraph_id: r.get(4)?,
                offset: r.get(5)?,
            },
            quote: r.get(6)?,
            prefix: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
            suffix: r.get::<_, Option<String>>(8)?.unwrap_or_default(),
            anchored: r.get(9)?,
        },
        "article" => Target::Article,
        _ => Target::Issue,
    };
    let source: duibao_contracts::annotation::Source =
        serde_json::from_str(&r.get::<_, String>(11)?)?;
    let color = match r.get::<_, Option<i64>>(16)? {
        Some(_) => Some(color_row(r, 16)?),
        None => None,
    };
    // 重新识别后 slug 可能变了，永久链接用现在的
    let current: Option<String> = r.get(21)?;
    let slug = match target {
        Target::Issue => None,
        _ => current.as_deref().or(source.article_slug.as_deref()),
    };
    let permalink = permalink(&source.date, slug, &target);
    let tags = marks::tag_names(conn, marks::Owner::Annotation, &id)?;
    Ok(Annotation {
        schema_version: SCHEMA_VERSION,
        id,
        target,
        color,
        tags,
        note_markdown: r.get(10)?,
        source,
        reading_seconds: r.get(12)?,
        created_at: r.get(13)?,
        updated_at: r.get(14)?,
        deleted_at: r.get(15)?,
        permalink,
    })
}

impl Library {
    /// 新建或更新（按 `id`）。`permalink` 由本模块生成，传入值忽略；颜色只取 `id`。
    pub fn save_annotation(&mut self, a: &Annotation) -> Result<()> {
        if a.id.is_empty() {
            return Err(Error::Invalid("标注缺少 id".into()));
        }
        let tx = self.conn.transaction()?;
        let issue_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM issues WHERE paper = ?1 AND date = ?2",
                [&a.source.paper, &a.source.date],
                |r| r.get(0),
            )
            .optional()?;
        let article_id: Option<i64> = match (&a.target, issue_id, &a.source.article_slug) {
            (Target::Issue, ..) => None,
            (_, Some(issue), Some(slug)) => tx
                .query_row(
                    "SELECT id FROM articles WHERE issue_id = ?1 AND slug = ?2",
                    params![issue, slug],
                    |r| r.get(0),
                )
                .optional()?,
            _ => None,
        };
        let (scope, range) = match &a.target {
            Target::Range {
                start,
                end,
                quote,
                prefix,
                suffix,
                anchored,
            } => (
                "range",
                Some((start, end, quote, prefix, suffix, *anchored)),
            ),
            Target::Article => ("article", None),
            Target::Issue => ("issue", None),
        };
        // 已有的标注保持原来的归属：文章可能已被重新识别、改了 slug
        tx.execute(
            "INSERT INTO annotations (id, scope, issue_id, article_id, color_id, start_pid,
               start_offset, end_pid, end_offset, quote, prefix, suffix, anchored, note_markdown,
               source, reading_seconds, created_at, updated_at, deleted_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
             ON CONFLICT(id) DO UPDATE SET scope=?2,
               issue_id=COALESCE(issue_id, ?3), article_id=COALESCE(article_id, ?4),
               color_id=?5, start_pid=?6, start_offset=?7, end_pid=?8, end_offset=?9,
               quote=?10, prefix=?11, suffix=?12, anchored=?13, note_markdown=?14, source=?15,
               reading_seconds=?16, updated_at=?18, deleted_at=?19",
            params![
                a.id,
                scope,
                issue_id,
                article_id,
                a.color.as_ref().map(|c| c.id),
                range.map(|r| &r.0.paragraph_id),
                range.map(|r| r.0.offset),
                range.map(|r| &r.1.paragraph_id),
                range.map(|r| r.1.offset),
                range.map(|r| r.2),
                range.map(|r| r.3),
                range.map(|r| r.4),
                range.is_none_or(|r| r.5),
                a.note_markdown,
                serde_json::to_string(&a.source)?,
                a.reading_seconds,
                a.created_at,
                a.updated_at,
                a.deleted_at,
            ],
        )?;
        marks::set_tags(&tx, marks::Owner::Annotation, &a.id, &a.tags)?;
        tx.commit()?;
        Ok(())
    }

    pub fn annotation(&self, id: &str) -> Result<Annotation> {
        let mut stmt = self.conn.prepare(&format!("{SELECT} WHERE n.id = ?1"))?;
        let mut rows = stmt.query([id])?;
        let row = rows.next()?.ok_or(Error::NotFound)?;
        read(&self.conn, row)
    }

    /// 按出处日期、版面顺序、段落和位置排列。
    pub fn annotations(&self, f: &AnnotationFilter) -> Result<Vec<Annotation>> {
        let mut sql = format!("{SELECT} WHERE 1=1");
        let mut args: Vec<Value> = Vec::new();
        if !f.include_deleted {
            sql.push_str(" AND n.deleted_at IS NULL");
        }
        let text = |v: &Option<String>| v.clone().map(Value::Text);
        for (value, clause) in [
            (f.issue_id.map(Value::Integer), "n.issue_id = ?"),
            (f.article_id.map(Value::Integer), "n.article_id = ?"),
            (f.color_id.map(Value::Integer), "n.color_id = ?"),
            (
                text(&f.tag),
                "EXISTS (SELECT 1 FROM annotation_tags x JOIN tags t ON t.id = x.tag_id
                         WHERE x.annotation_id = n.id AND t.name = ?)",
            ),
            (text(&f.date_from), "json_extract(n.source, '$.date') >= ?"),
            (text(&f.date_to), "json_extract(n.source, '$.date') <= ?"),
            (text(&f.section), "json_extract(n.source, '$.section') = ?"),
            (
                text(&f.author),
                "EXISTS (SELECT 1 FROM json_each(n.source, '$.authors') WHERE value = ?)",
            ),
        ] {
            if let Some(value) = value {
                sql.push_str(" AND ");
                sql.push_str(clause);
                args.push(value);
            }
        }
        sql.push_str(
            " ORDER BY json_extract(n.source, '$.date') DESC, a.position,
              CAST(substr(n.start_pid, 2) AS INTEGER), n.start_offset, n.created_at",
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params_from_iter(args))?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(read(&self.conn, row)?);
        }
        Ok(out)
    }

    fn set_annotation_deleted(&self, id: &str, deleted_at: Option<String>) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE annotations SET deleted_at = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, deleted_at, now()],
        )?;
        if n == 0 { Err(Error::NotFound) } else { Ok(()) }
    }

    /// 软删除，可用 `restore_annotation` 撤销。
    pub fn delete_annotation(&self, id: &str) -> Result<()> {
        self.set_annotation_deleted(id, Some(now()))
    }

    pub fn restore_annotation(&self, id: &str) -> Result<()> {
        self.set_annotation_deleted(id, None)
    }

    pub fn colors(&self) -> Result<Vec<Color>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, hex, style, hotkey FROM colors
             WHERE deleted_at IS NULL ORDER BY position, id",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(color_row(row, 0)?);
        }
        Ok(out)
    }

    /// `id` 为 0 时新建（最多 9 种），否则修改。快捷键从别的颜色上挪过来。返回颜色 ID。
    pub fn save_color(&mut self, c: &Color) -> Result<i64> {
        if c.hotkey.is_some_and(|k| !(1..=9).contains(&k)) {
            return Err(Error::Invalid("快捷键只能是 1–9".into()));
        }
        let tx = self.conn.transaction()?;
        if let Some(key) = c.hotkey {
            tx.execute(
                "UPDATE colors SET hotkey = NULL WHERE hotkey = ?1 AND id <> ?2",
                params![key, c.id],
            )?;
        }
        let style = enum_str(c.style)?;
        let id = if c.id == 0 {
            let count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM colors WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?;
            if count >= 9 {
                return Err(Error::Invalid("最多 9 种颜色".into()));
            }
            tx.execute(
                "INSERT INTO colors (name, hex, style, hotkey, position)
                 VALUES (?1,?2,?3,?4, (SELECT COALESCE(MAX(position), 0) + 1 FROM colors))",
                params![c.name, c.hex, style, c.hotkey],
            )?;
            tx.last_insert_rowid()
        } else {
            let n = tx.execute(
                "UPDATE colors SET name = ?2, hex = ?3, style = ?4, hotkey = ?5 WHERE id = ?1",
                params![c.id, c.name, c.hex, style, c.hotkey],
            )?;
            if n == 0 {
                return Err(Error::NotFound);
            }
            c.id
        };
        tx.commit()?;
        Ok(id)
    }

    /// 软删除：已经用这个颜色的标注照常显示。
    pub fn delete_color(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE colors SET deleted_at = ?2, hotkey = NULL WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }
}
