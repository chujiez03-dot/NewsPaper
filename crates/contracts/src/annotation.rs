//! 标注对象：annotate（M5）创建，library（M3）保存，export（M7）读取。

use crate::common::SourceRegion;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Annotation {
    pub schema_version: u32,
    /// UUID
    pub id: String,
    pub target: Target,
    /// 划线必有颜色；整篇、整期笔记为 null
    pub color: Option<Color>,
    pub tags: Vec<String>,
    pub note_markdown: Option<String>,
    /// 创建时的出处快照，重新识别版面后仍可引用
    pub source: Source,
    /// 创建时本篇已累计的阅读时长
    pub reading_seconds: u32,
    /// RFC 3339 UTC
    pub created_at: String,
    pub updated_at: String,
    /// 软删除，支持撤销
    pub deleted_at: Option<String>,
    /// 见 docs/contracts/README.md「永久链接」
    pub permalink: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum Target {
    Range {
        start: Position,
        /// 不含该位置
        end: Position,
        /// 原文片段，以及前后各约 30 个字符，用于重新定位
        quote: String,
        prefix: String,
        suffix: String,
        /// 重新识别后找不到原文时为 false
        anchored: bool,
    },
    Article,
    Issue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Position {
    pub paragraph_id: String,
    /// 段内偏移，按 Unicode 码点计
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Color {
    pub id: i64,
    pub name: String,
    pub hex: String,
    pub style: MarkStyle,
    /// 1–9
    pub hotkey: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkStyle {
    Highlight,
    Underline,
    Wavy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Source {
    pub paper: String,
    pub date: String,
    pub volume: Option<String>,
    pub number: Option<String>,
    /// 整期笔记时以下字段为空
    pub page_label: Option<String>,
    pub section: Option<String>,
    pub article_slug: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    pub regions: Vec<SourceRegion>,
}
