//! 主题本：保存下来的筛选条件（表 `collections`），打开时现查，新标注自动进来。

use crate::{AnnotationQuery, Error, Library, Result, now};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub filter: AnnotationQuery,
    pub created_at: String,
}

impl Library {
    /// 按建立顺序。
    pub fn collections(&self) -> Result<Vec<Collection>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, filter, created_at FROM collections ORDER BY id")?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                filter: serde_json::from_str(&r.get::<_, String>(2)?)?,
                created_at: r.get(3)?,
            });
        }
        Ok(out)
    }

    /// `id` 为 0 时新建。分页和「只看已删除」不保存。返回 ID。
    pub fn save_collection(&self, id: i64, name: &str, filter: &AnnotationQuery) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("主题本名字为空".into()));
        }
        let filter = serde_json::to_string(&AnnotationQuery {
            deleted: false,
            offset: 0,
            limit: 0,
            ..filter.clone()
        })?;
        if id == 0 {
            self.conn.execute(
                "INSERT INTO collections (name, filter, created_at) VALUES (?1,?2,?3)",
                params![name, filter, now()],
            )?;
            return Ok(self.conn.last_insert_rowid());
        }
        let n = self.conn.execute(
            "UPDATE collections SET name = ?2, filter = ?3 WHERE id = ?1",
            params![id, name, filter],
        )?;
        if n == 0 { Err(Error::NotFound) } else { Ok(id) }
    }

    /// 只删主题本本身，里面的标注和标签不动。
    pub fn delete_collection(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM collections WHERE id = ?1", [id])?;
        Ok(())
    }
}
