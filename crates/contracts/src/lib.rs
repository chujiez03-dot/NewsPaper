//! 模块间的数据格式。改动前先问（见根目录 CLAUDE.md）。
//! JSON Schema 由这些类型生成到 docs/contracts/。

pub mod annotation;
pub mod article;
pub mod common;
pub mod issue;
pub mod page;

pub const SCHEMA_VERSION: u32 = 1;

/// SQLite 表结构（唯一来源：docs/contracts/schema.sql）。
pub const SCHEMA_SQL: &str = include_str!("../../../docs/contracts/schema.sql");
