//! 把 importer → layout → library 串起来。
//! 资料库锁只在 `stage` 和 `commit` 时持有；解析和排版不持锁。

use crate::lock;
use duibao_contracts::common::Rect;
use duibao_contracts::page::PageDocument;
use duibao_importer::Importer;
use duibao_layout::{Crop, Cropper, IssueMeta, analyze};
use duibao_library::{Library, Stage, Staging};
use serde::Serialize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) const NO_PDFIUM: &str = "缺少 pdfium.dll，请先运行 fetch-pdfium.ps1";
/// 插图裁图的清晰度和 WebP 质量。
const CROP_DPI: f32 = 200.0;
const CROP_QUALITY: f32 = 80.0;
const FIGURE_DIR: &str = "图片";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub(crate) enum Step {
    Reading { done: u32, total: u32 },
    Layout,
    Saving,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ImportProgress {
    pub file: String,
    pub index: usize,
    pub count: usize,
    #[serde(flatten)]
    pub step: Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Imported,
    Duplicate,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ImportOutcome {
    pub file: String,
    pub status: Status,
    pub issue_id: Option<i64>,
    pub message: Option<String>,
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// 任何失败（包括依赖库 panic）都变成结果里的一句话。
pub(crate) fn import_one(
    library: &Mutex<Library>,
    pdfium_dirs: &[PathBuf],
    pdf: &Path,
    progress: &mut dyn FnMut(Step),
) -> ImportOutcome {
    let result = catch_unwind(AssertUnwindSafe(|| run(library, pdfium_dirs, pdf, progress)))
        .unwrap_or_else(|_| Err("这份 PDF 处理时出错，没有导入".into()));
    let (status, issue_id, message) = match result {
        Ok((status, id)) => (status, Some(id), None),
        Err(message) => (Status::Failed, None, Some(message)),
    };
    ImportOutcome {
        file: file_name(pdf),
        status,
        issue_id,
        message,
    }
}

fn run(
    library: &Mutex<Library>,
    pdfium_dirs: &[PathBuf],
    pdf: &Path,
    progress: &mut dyn FnMut(Step),
) -> Result<(Status, i64), String> {
    // 先查文件是否存在：importer 加载 dll 失败后本进程内不会重试
    let dll_dir = pdfium_dirs
        .iter()
        .find(|dir| dir.join("pdfium.dll").is_file())
        .ok_or(NO_PDFIUM)?;
    let importer = Importer::new(dll_dir).map_err(|e| e.to_string())?;

    let stage = lock(library).stage(pdf).map_err(|e| e.to_string())?;
    let staging = match stage {
        Stage::Duplicate { issue_id } => return Ok((Status::Duplicate, issue_id)),
        Stage::New(staging) => staging,
    };

    // importer 靠文件名兜底读日期，暂存文件叫「原版.pdf」，读不出时用原文件名再试一次
    let source = staging.pdf();
    let mut report = |p: duibao_importer::Progress| {
        progress(Step::Reading {
            done: p.done,
            total: p.total,
        })
    };
    let imported = match importer.import(&source, staging.dir(), &mut report) {
        Err(duibao_importer::Error::NoDate) => importer.import(pdf, staging.dir(), &mut report),
        other => other,
    }
    .map_err(|e| e.to_string())?;

    progress(Step::Layout);
    let meta = IssueMeta {
        paper: imported.info.paper,
        date: imported.info.date,
        weekend: imported.info.weekend,
        volume: imported.info.volume,
        number: imported.info.number,
    };
    let mut cropper = RegionCropper {
        importer: &importer,
        staging: &staging,
    };
    let layout = analyze(&meta, &imported.pages, &mut cropper);

    progress(Step::Saving);
    let id = lock(library)
        .commit(staging, &layout.manifest, &layout.articles)
        .map_err(|e| e.to_string())?;
    Ok((Status::Imported, id))
}

struct RegionCropper<'a> {
    importer: &'a Importer,
    staging: &'a Staging,
}

impl Cropper for RegionCropper<'_> {
    fn crop(&mut self, page: &PageDocument, rect: Rect, name: &str) -> Result<Crop, String> {
        let bitmap = self
            .importer
            .render_region(
                &self.staging.pdf(),
                page.pdf_page_index,
                page.spread_half,
                rect,
                CROP_DPI,
            )
            .map_err(|e| e.to_string())?;
        let data = bitmap.to_webp(CROP_QUALITY).map_err(|e| e.to_string())?;
        let safe: String = name
            .chars()
            .map(|c| if "<>:\"/\\|?*".contains(c) { '-' } else { c })
            .collect();
        let path = format!("{FIGURE_DIR}/{safe}.webp");
        let dir = self.staging.dir();
        std::fs::create_dir_all(dir.join(FIGURE_DIR)).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(&path), data).map_err(|e| e.to_string())?;
        Ok(Crop {
            path,
            width_px: bitmap.width,
            height_px: bitmap.height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_pdfium_reports_in_chinese() {
        let dir = tempfile::tempdir().unwrap();
        let library = Mutex::new(Library::open(dir.path().join("库")).unwrap());
        let outcome = import_one(
            &library,
            &[dir.path().to_path_buf()],
            Path::new("某期.pdf"),
            &mut |_| {},
        );
        assert_eq!(outcome.status, Status::Failed);
        assert_eq!(outcome.message.as_deref(), Some(NO_PDFIUM));
    }

    /// 缺样张或 pdfium.dll 时跳过。
    #[test]
    fn imports_sample_without_holding_the_lock_while_parsing() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dll = root.join("crates/importer/pdfium");
        let pdf = root.join("fixtures/wallstreetjournal_20261216_TheWallStreetJournal.pdf");
        if !pdf.exists() || !dll.join("pdfium.dll").exists() {
            eprintln!("跳过：缺样张或 pdfium.dll");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let library = Mutex::new(Library::open(dir.path().join("库")).unwrap());
        let mut held = Vec::new();
        let dirs = [dll];
        let outcome = import_one(&library, &dirs, &pdf, &mut |step| {
            if step != Step::Saving && library.try_lock().is_err() {
                held.push(step);
            }
        });
        assert_eq!(outcome.status, Status::Imported, "{:?}", outcome.message);
        assert!(held.is_empty(), "解析或排版时锁被占用：{held:?}");

        let lib = library.lock().unwrap();
        let id = outcome.issue_id.unwrap();
        let toc = lib.toc(id).unwrap();
        let folder = lib.issue_dir(id).unwrap();
        let mut figures = 0;
        for entry in toc.sections.iter().flat_map(|s| &s.articles) {
            for figure in lib.article(entry.id).unwrap().article.figures {
                assert!(folder.join(&figure.path).is_file(), "{}", figure.path);
                figures += 1;
            }
        }
        assert!(figures > 0);
        let regions = crate::commands::regions_of_issue(&lib, id).unwrap();
        let json = serde_json::to_value(&regions).unwrap();
        let listed: usize = toc.sections.iter().map(|s| s.articles.len()).sum();
        assert_eq!(regions.len(), listed);
        assert!(json[0]["paragraphs"][0]["regions"][0]["page_label"].is_string());
        drop(lib);
        let again = import_one(&library, &dirs, &pdf, &mut |_| {});
        assert_eq!(again.status, Status::Duplicate);
    }
}
