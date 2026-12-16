use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 页面坐标，单位 pt（1/72 英寸）；原点在页面左上角，y 向下。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// 原版上的一块区域，用于原版对照和定位。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SourceRegion {
    /// 版号，如 "A1"
    pub page_label: String,
    pub rect: Rect,
}
