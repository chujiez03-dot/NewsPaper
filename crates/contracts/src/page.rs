//! 页面对象：importer（M1）输出，layout（M2）输入。

use crate::common::Rect;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PageDocument {
    pub schema_version: u32,
    /// "2026-12-16"；周末版用周六日期
    pub issue_date: String,
    /// PDF 里的页序号，从 0 开始
    pub pdf_page_index: u32,
    /// 版号，如 "A1"
    pub label: String,
    /// 跨页大图版拆成两个页面对象时标明左右，否则为 null
    pub spread_half: Option<SpreadHalf>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub kind: PageKind,
    pub text_source: TextSource,
    pub blocks: Vec<TextBlock>,
    pub images: Vec<ImageRegion>,
    /// 相对本期文件夹的路径
    pub thumbnail_path: String,
    pub image_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpreadHalf {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
    /// 进入重排
    News,
    /// 行情数据页，只保留原版图片
    Data,
    /// 整版广告，默认隐藏
    Ad,
    /// 填字游戏等其他不适合重排的页
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextSource {
    TextLayer,
    Ocr,
    /// 乱码或缺字且 OCR 不可用
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TextBlock {
    /// 页内唯一，如 "b1"
    pub id: String,
    pub rect: Rect,
    pub lines: Vec<TextLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TextLine {
    pub rect: Rect,
    pub spans: Vec<TextSpan>,
}

/// 一行内字体、字号、颜色、角度都相同的连续文字。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TextSpan {
    pub text: String,
    pub rect: Rect,
    /// PDF 字体名，去掉子集前缀
    pub font: String,
    pub size_pt: f32,
    /// "#rrggbb"
    pub color: String,
    /// 顺时针角度；斜向水印靠它识别
    pub rotation_deg: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ImageRegion {
    /// 页内唯一，如 "i1"
    pub id: String,
    pub rect: Rect,
}
