//! 文章对象：layout（M2）输出，library（M3）入库，阅读界面使用。

use crate::common::SourceRegion;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Article {
    pub schema_version: u32,
    /// 期内唯一：版号 + 英文标题缩写，如 "A1-sample-headline-one"
    pub slug: String,
    pub issue_date: String,
    /// 起始版号
    pub page_label: String,
    /// 版块，如 "U.S. News"
    pub section: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    /// 整篇在原版上占的区域（含跳版部分）
    pub regions: Vec<SourceRegion>,
    pub paragraphs: Vec<Paragraph>,
    pub figures: Vec<Figure>,
    pub word_count: u32,
    /// 0.0–1.0，低分时界面显示小黄点
    pub confidence: f32,
    /// 低分原因，如 "jump_unmatched"
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Paragraph {
    /// 文章内稳定 ID："p1"、"p2"…… 生成后不重排、不复用
    pub id: String,
    pub kind: ParagraphKind,
    /// 纯文本；字符位置按 Unicode 码点计
    pub text: String,
    pub regions: Vec<SourceRegion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParagraphKind {
    Body,
    Subhead,
    PullQuote,
    ListItem,
}

/// 插图（照片、图表），连同说明和署名。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Figure {
    /// 文章内唯一："f1"
    pub id: String,
    pub kind: FigureKind,
    /// 主图放在标题和导语之后
    pub is_lead: bool,
    /// 插在哪个段落之后；null 表示放在正文之前
    pub after_paragraph: Option<String>,
    /// 裁图路径，相对本期文件夹
    pub path: String,
    pub width_px: u32,
    pub height_px: u32,
    pub caption: Option<String>,
    pub credit: Option<String>,
    pub source: SourceRegion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FigureKind {
    Photo,
    Chart,
}
