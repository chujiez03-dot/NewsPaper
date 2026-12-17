//! duibao-importer：职责见本目录 README.md。

mod classify;
mod images;
mod issue_info;
mod ocr;
mod pdf;
mod region;
mod spread;
mod text;

pub use issue_info::IssueInfo;
pub use region::{RegionSource, RegionText, RegionTextKind};

use duibao_contracts::SCHEMA_VERSION;
use duibao_contracts::common::Rect;
use duibao_contracts::page::{
    ImageRegion, PageDocument, PageKind, SpreadHalf, TextLine, TextSource,
};
use pdfium_render::prelude::*;
use std::path::Path;
use std::sync::mpsc;

const PAGE_DIR: &str = "页面";
const PAGE_DPI: f32 = 150.0;
const OCR_DPI: f32 = 220.0;
const THUMB_WIDTH: f32 = 300.0;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("无法加载 pdfium.dll：{0}")]
    Library(String),
    #[error("读取 PDF 失败：{0}")]
    Pdf(#[from] PdfiumError),
    #[error("写文件失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("图片编码失败：{0}")]
    WebP(String),
    #[error("读不出报纸日期（报头和文件名都没有）")]
    NoDate,
}

pub type Result<T> = std::result::Result<T, Error>;

/// RGBA8 位图。
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// 按 PDF 页计数（跨页算一页）。
#[derive(Debug, Clone, Copy)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone)]
pub struct ImportResult {
    pub info: IssueInfo,
    pub pages: Vec<PageDocument>,
}

/// 待编码的图：位图、质量、相对输出目录的路径。
type Job = (Bitmap, f32, String);

pub struct Importer {
    pdfium: &'static Pdfium,
}

impl Importer {
    /// `pdfium_dir`：pdfium.dll 所在目录。
    pub fn new(pdfium_dir: &Path) -> Result<Self> {
        Ok(Importer {
            pdfium: pdf::pdfium(pdfium_dir)?,
        })
    }

    /// 页面图和缩略图写到 `out_dir/页面/`。
    pub fn import(
        &self,
        pdf_path: &Path,
        out_dir: &Path,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<ImportResult> {
        let document = self.pdfium.load_pdf_from_file(pdf_path, None)?;
        std::fs::create_dir_all(out_dir.join(PAGE_DIR))?;

        // 编码放到另一个线程；通道只留 1 个位置，内存里最多两三张位图
        let (send, receive) = mpsc::sync_channel::<Job>(1);
        std::thread::scope(|scope| {
            let encoder = scope.spawn(move || -> Result<()> {
                for (bitmap, quality, path) in receive {
                    std::fs::write(out_dir.join(path), bitmap.to_webp(quality)?)?;
                }
                Ok(())
            });
            let result = read_pages(&document, pdf_path, &send, progress);
            drop(send);
            // 编码失败时发送端也会出错，先报编码的原因
            encoder.join().expect("编码线程崩溃")?;
            result
        })
    }

    /// 裁图、放大用。`rect` 是该页面对象里的坐标（pt）。
    pub fn render_region(
        &self,
        pdf_path: &Path,
        pdf_page_index: u32,
        half: Option<SpreadHalf>,
        rect: Rect,
        dpi: f32,
    ) -> Result<Bitmap> {
        let document = self.pdfium.load_pdf_from_file(pdf_path, None)?;
        let page = document.pages().get(pdf_page_index as i32)?;
        let offset = match half {
            Some(SpreadHalf::Right) => page.width().value / 2.0,
            _ => 0.0,
        };
        let region = Rect {
            x: rect.x + offset,
            ..rect
        };
        pdf::render(&page, region, dpi / 72.0)
    }

    /// 第 `ordinal` 个页面（按导入顺序，跨页算左右两页）在 PDF 里的页号和左右半页。
    /// 只读页面尺寸；超出页数返回 None。
    pub fn locate_page(
        &self,
        pdf_path: &Path,
        ordinal: u32,
    ) -> Result<Option<(u32, Option<SpreadHalf>)>> {
        let document = self.pdfium.load_pdf_from_file(pdf_path, None)?;
        region::locate(&document, ordinal)
    }

    /// 框选取字：先取文字层；框内没有文字或乱码时用 Windows OCR 识别框内图像。
    /// `rect` 是该页面（跨页时为半页）里的坐标，单位 pt。取完立即释放文档，不写文件。
    pub fn text_in_region(
        &self,
        pdf_path: &Path,
        pdf_page_index: u32,
        half: Option<SpreadHalf>,
        rect: Rect,
    ) -> Result<RegionText> {
        let document = self.pdfium.load_pdf_from_file(pdf_path, None)?;
        region::extract(&document, pdf_page_index, half, rect)
    }
}

fn read_pages(
    document: &PdfDocument,
    pdf_path: &Path,
    send: &mpsc::SyncSender<Job>,
    progress: &mut dyn FnMut(Progress),
) -> Result<ImportResult> {
    let total = document.pages().len() as u32;
    let mut info = None;
    let mut pages: Vec<PageDocument> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut normal_width = 0.0;

    for (index, page) in document.pages().iter().enumerate() {
        let raw = pdf::extract(&page)?;
        if index == 0 {
            normal_width = raw.width;
            let masthead = plain_text(&text::lines(&raw.glyphs));
            let name = pdf_path.file_name().unwrap_or_default().to_string_lossy();
            info = issue_info::read(&masthead, &name);
        }
        let date = &info.as_ref().ok_or(Error::NoDate)?.date;

        let parts: Vec<(Option<SpreadHalf>, pdf::RawPage)> =
            if spread::is_spread(raw.width, normal_width) {
                spread::split(raw).map(|(h, p)| (Some(h), p)).into()
            } else {
                vec![(None, raw)]
            };

        for (half, raw) in parts {
            let region = Rect {
                x: match half {
                    Some(SpreadHalf::Right) => raw.width,
                    _ => 0.0,
                },
                y: 0.0,
                width: raw.width,
                height: raw.height,
            };
            let lines = text::lines(&raw.glyphs);
            let label = classify::unique_label(classify::label(&lines), &labels);
            labels.push(label.clone());
            let (lines, kind, source) = check_text(&page, region, &raw, lines)?;

            let image_path = format!("{PAGE_DIR}/{label}.webp");
            let thumbnail_path = format!("{PAGE_DIR}/{label}.thumb.webp");
            for (scale, quality, path) in [
                (PAGE_DPI / 72.0, 72.0, &image_path),
                (THUMB_WIDTH / region.width, 70.0, &thumbnail_path),
            ] {
                let bitmap = pdf::render(&page, region, scale)?;
                if send.send((bitmap, quality, path.clone())).is_err() {
                    return Err(Error::WebP("编码线程已退出".into()));
                }
            }

            let images = raw.images.iter().enumerate();
            pages.push(PageDocument {
                schema_version: SCHEMA_VERSION,
                issue_date: date.clone(),
                pdf_page_index: index as u32,
                label,
                spread_half: half,
                width_pt: raw.width,
                height_pt: raw.height,
                kind,
                text_source: source,
                blocks: text::blocks(lines),
                images: images
                    .map(|(i, &rect)| ImageRegion {
                        id: format!("i{}", i + 1),
                        rect,
                    })
                    .collect(),
                thumbnail_path,
                image_path,
            });
        }
        progress(Progress {
            done: index as u32 + 1,
            total,
        });
    }

    Ok(ImportResult {
        info: info.ok_or(Error::NoDate)?,
        pages,
    })
}

/// 分类；文字层乱码或缺失时改用 OCR。
fn check_text(
    page: &PdfPage,
    region: Rect,
    raw: &pdf::RawPage,
    lines: Vec<TextLine>,
) -> Result<(Vec<TextLine>, PageKind, TextSource)> {
    let plain = plain_text(&lines);
    let kind = classify::classify(&raw.glyphs, &plain);
    // 几乎没有文字层但有大图：可能是扫描页
    let scanned = raw.glyphs.len() < 50
        && raw
            .images
            .iter()
            .any(|r| r.width * r.height > raw.width * raw.height * 0.5);
    // 行情表几乎没有常用词，只保留原版图片，不做乱码判断
    if !scanned && (kind == PageKind::Data || !classify::is_garbled(&plain)) {
        return Ok((lines, kind, TextSource::TextLayer));
    }
    let longest = region.width.max(region.height);
    let scale = (OCR_DPI / 72.0).min(ocr::max_dimension() as f32 / longest);
    let bitmap = pdf::render(page, region, scale)?;
    Ok(match ocr::recognize(&bitmap, scale) {
        Some(found) => {
            // 扫描页没有字体信息，只能看识别出多少字
            let kind = if scanned && plain_text(&found).len() > 1500 {
                PageKind::News
            } else {
                kind
            };
            (found, kind, TextSource::Ocr)
        }
        None => (Vec::new(), kind, TextSource::None),
    })
}

fn plain_text(lines: &[TextLine]) -> String {
    let mut out = String::new();
    for line in lines {
        for span in &line.spans {
            out.push_str(&span.text);
        }
        out.push('\n');
    }
    out
}
