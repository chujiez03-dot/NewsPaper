//! 本期清单（本期.json）：layout（M2）输出，library（M3）入库。

use crate::page::PageKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IssueManifest {
    pub schema_version: u32,
    pub paper: String,
    /// "2026-12-16"；周末版用周六日期
    pub date: String,
    pub weekend: bool,
    pub volume: Option<String>,
    pub number: Option<String>,
    /// 按版面顺序
    pub sections: Vec<Section>,
    /// 头版 What's News 摘要
    pub whats_news: Vec<String>,
    pub pages: Vec<PageSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Section {
    pub name: String,
    pub article_slugs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PageSummary {
    pub label: String,
    pub kind: PageKind,
    pub thumbnail_path: String,
    pub image_path: String,
}
