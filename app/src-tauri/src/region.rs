//! 框选取字的命令：只做接线。读一期的原版 PDF，取框内文字，用完即释放，不写任何东西。

use crate::AppState;
use crate::commands::{library, text};
use crate::import::NO_PDFIUM;
use duibao_contracts::common::Rect;
use duibao_importer::{Importer, RegionSource, RegionTextKind};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

/// 库里留着的原版文件名（见 crates/library）。
const ORIGINAL_PDF: &str = "原版.pdf";

#[derive(Debug, Serialize)]
pub(crate) struct RegionTextView {
    text: String,
    /// "text" | "empty" | "garbled" | "ocr_unavailable"
    kind: &'static str,
    /// "layer"（PDF 文字层）| "ocr"（Windows 文字识别，可能有错字）
    source: &'static str,
}

/// `page_index`：本期页面列表里的序号（`toc.pages` 的下标，跨页算左右两页）。
/// `rect`：该页面里的区域，单位 pt，原点在页面左上角。
#[tauri::command]
pub(crate) async fn extract_region_text(
    app: AppHandle,
    state: State<'_, AppState>,
    issue_id: i64,
    page_index: u32,
    rect: Rect,
) -> Result<RegionTextView, String> {
    let pdf = library(&state)?
        .issue_dir(issue_id)
        .map_err(text)?
        .join(ORIGINAL_PDF);
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        read(&state.pdfium_dirs, &pdf, page_index, rect)
    })
    .await
    .map_err(|_| "取字时程序出了点问题，请再试一次".to_string())?
}

fn read(
    pdfium_dirs: &[std::path::PathBuf],
    pdf: &std::path::Path,
    page_index: u32,
    rect: Rect,
) -> Result<RegionTextView, String> {
    if !pdf.is_file() {
        return Err("找不到这一期的原版文件".into());
    }
    // 先查文件是否存在：importer 加载 dll 失败后本进程内不会重试
    let dir = pdfium_dirs
        .iter()
        .find(|dir| dir.join("pdfium.dll").is_file())
        .ok_or(NO_PDFIUM)?;
    let importer = Importer::new(dir).map_err(|e| e.to_string())?;
    let (index, half) = importer
        .locate_page(pdf, page_index)
        .map_err(|e| e.to_string())?
        .ok_or("这一页不在原版文件里")?;
    let got = importer
        .text_in_region(pdf, index, half, rect)
        .map_err(|e| e.to_string())?;
    Ok(RegionTextView {
        text: got.text,
        kind: match got.kind {
            RegionTextKind::Text => "text",
            RegionTextKind::Empty => "empty",
            RegionTextKind::Garbled => "garbled",
            RegionTextKind::OcrUnavailable => "ocr_unavailable",
        },
        source: match got.source {
            RegionSource::TextLayer => "layer",
            RegionSource::Ocr => "ocr",
        },
    })
}
