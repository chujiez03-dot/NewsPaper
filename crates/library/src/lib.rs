//! duibao-library：资料库文件夹和 library.db。职责见本目录 README.md。
//!
//! 资料库根目录由调用方传入，这里没有默认路径。其他模块只通过 [`Library`] 访问数据库。

mod anchor;
mod annotations;
mod backup;
mod collections;
mod delete;
mod html;
mod import;
mod marks;
mod overview;
mod paths;
mod query;
mod relayout;
mod search;
mod trash;
mod vocab;

pub use annotations::AnnotationFilter;
pub use collections::Collection;
pub use delete::{IssueFootprint, Removal, parse_time};
pub use import::{Stage, Staging};
pub use marks::{Bookmark, Flag, Progress, Tag};
pub use overview::{
    AnnotationFacets, AnnotationPage, AnnotationQuery, AnnotationRow, ArticleOption, IssueOption,
};
pub use query::{ArticleEntry, ArticleRecord, IssueSummary, Toc, TocSection};
pub use relayout::RelayoutReport;
pub use search::{HitKind, SearchHit, SearchQuery};
pub use trash::{TRASH_KEEP_DAYS, purge_trash};
pub use vocab::{
    NewContext, VocabContext, VocabItem, VocabPage, VocabQuery, VocabSchedule, VocabWord,
};

use duibao_contracts::{SCHEMA_SQL, SCHEMA_VERSION};
use rusqlite::Connection;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("数据库错误：{0}")]
    Db(#[from] rusqlite::Error),
    #[error("读写文件失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("打包备份失败：{0}")]
    Zip(#[from] zip::result::ZipError),
    /// 同一报纸同一天已经有另一个文件入库；要替换请走 `relayout` 或先删除。
    #[error("{date} 的报纸已经入库（文件内容不同）")]
    DateConflict { issue_id: i64, date: String },
    #[error("找不到记录")]
    NotFound,
    #[error("资料库版本 {0} 比本程序新，请升级程序")]
    NewerVersion(i64),
    #[error("数据不合法：{0}")]
    Invalid(String),
    /// 操作失败，把文件夹移回原处也失败了：文件夹留在 `path`，没有被清理。
    #[error("操作失败（{first}），且移回原处也失败（{second}）；文件夹留在 {path}")]
    RollbackFailed {
        first: String,
        second: String,
        path: String,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

/// 打开的资料库。不是线程安全的，跨线程使用时由调用方加锁。
pub struct Library {
    root: PathBuf,
    conn: Connection,
}

impl Library {
    /// 打开 `root` 处的资料库，不存在就新建。
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref();
        if root.as_os_str().is_empty() {
            return Err(Error::Invalid("资料库路径为空".into()));
        }
        fs::create_dir_all(root)?;
        let conn = Connection::open(root.join("library.db"))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;

        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            conn.execute_batch(&format!("BEGIN;\n{SCHEMA_SQL}\nCOMMIT;"))?;
        } else if version > i64::from(SCHEMA_VERSION) {
            return Err(Error::NewerVersion(version));
        }
        trash::recover_pending(root, &conn);
        // 上次导入中途退出留下的临时文件
        let _ = fs::remove_dir_all(root.join(import::STAGING_DIR));
        Ok(Library {
            root: root.to_path_buf(),
            conn,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

fn now() -> String {
    let t = OffsetDateTime::now_utc();
    t.replace_nanosecond(0)
        .unwrap_or(t)
        .format(&Rfc3339)
        .expect("RFC 3339")
}

/// 单元枚举 → 数据库里的 snake_case 文本。
fn enum_str<T: Serialize>(value: T) -> Result<String> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(Error::Invalid(format!("不是枚举值：{other}"))),
    }
}

fn enum_from<T: DeserializeOwned>(s: String) -> Result<T> {
    Ok(serde_json::from_value(serde_json::Value::String(s))?)
}

#[cfg(test)]
extern crate self as duibao_library;

#[cfg(test)]
mod rollback_tests;
