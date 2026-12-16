//! pdfium 封装：取字符和图片位置、渲染页面。坐标换算为「左上角原点、y 向下」。

use crate::{Bitmap, Error, Result};
use duibao_contracts::common::Rect;
use pdfium_render::prelude::*;
use std::path::Path;
use std::sync::OnceLock;

/// 一个字符及其样式；`font` 和 `color` 在同一段里重复出现。
#[derive(Debug, Clone)]
pub(crate) struct Glyph {
    pub ch: char,
    pub rect: Rect,
    pub font: String,
    pub size: f32,
    pub color: [u8; 3],
    pub rotation: f32,
}

impl Glyph {
    /// 词间空格：不带位置和样式，归入前一个字符所在的段。
    pub fn space() -> Self {
        Glyph {
            ch: ' ',
            rect: Rect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            font: String::new(),
            size: 0.0,
            color: [0; 3],
            rotation: 0.0,
        }
    }
}

pub(crate) struct RawPage {
    pub width: f32,
    pub height: f32,
    pub glyphs: Vec<Glyph>,
    pub images: Vec<Rect>,
}

/// pdfium 在一个进程里只能绑定一次。
pub(crate) fn pdfium(dir: &Path) -> Result<&'static Pdfium> {
    static PDFIUM: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();
    PDFIUM
        .get_or_init(|| {
            let lib = Pdfium::pdfium_platform_library_name_at_path(dir);
            Pdfium::bind_to_library(&lib)
                .map(Pdfium::new)
                .map_err(|e| format!("{}: {e}", lib.display()))
        })
        .as_ref()
        .map_err(|e| Error::Library(e.clone()))
}

pub(crate) fn extract(page: &PdfPage) -> Result<RawPage> {
    let crop = page.boundaries().bounding()?.bounds;
    let (left, top) = (crop.left().value, crop.top().value);
    let width = crop.right().value - left;
    let height = top - crop.bottom().value;
    let flip = |r: PdfRect| Rect {
        x: r.left().value - left,
        y: top - r.top().value,
        width: r.right().value - r.left().value,
        height: r.top().value - r.bottom().value,
    };

    let mut glyphs = Vec::new();
    for c in page.text()?.chars().iter() {
        // 控制字符（换行等）不带版面信息；软连字符按连字符处理。
        let Some(mut ch) = c.unicode_char() else {
            continue;
        };
        if c.is_hyphen().unwrap_or(false) || ch == '\u{2}' {
            ch = '-';
        }
        // 多数页面没有空格字形，词间空格由 pdfium 按间距补出（is_generated），要保留
        if ch.is_control() || (ch != ' ' && c.is_generated().unwrap_or(false)) {
            continue;
        }
        if ch == ' ' {
            glyphs.push(Glyph::space());
            continue;
        }
        let Ok(bounds) = c.loose_bounds() else {
            continue;
        };
        let rect = flip(bounds);
        // 裁切框外的内容读者看不到
        if rect.x > width || rect.y > height || rect.x + rect.width < 0.0 {
            continue;
        }
        let color = c
            .fill_color()
            .map(|c| [c.red(), c.green(), c.blue()])
            .unwrap_or_default();
        // pdfium 给的就是顺时针角度（斜向右上的水印为 315°）
        let angle = c.angle_degrees().unwrap_or(0.0);
        glyphs.push(Glyph {
            ch,
            rect,
            font: strip_subset(&c.font_name()).to_string(),
            size: c.scaled_font_size().value,
            color,
            rotation: (angle * 10.0).round() % 3600.0 / 10.0,
        });
    }

    let mut images = Vec::new();
    for object in page.objects().iter() {
        collect_images(&object, &mut images);
    }
    let images = images
        .into_iter()
        .filter_map(|r| clip(flip(r), width, height))
        .collect();

    Ok(RawPage {
        width,
        height,
        glyphs,
        images,
    })
}

fn collect_images(object: &PdfPageObject, out: &mut Vec<PdfRect>) {
    if object.object_type() == PdfPageObjectType::Image {
        if let Ok(bounds) = object.bounds() {
            out.push(bounds.to_rect());
        }
    } else if let Some(form) = object.as_x_object_form_object() {
        for child in form.iter() {
            collect_images(&child, out);
        }
    }
}

/// 裁到页面内；太小的（细线、色块切片）丢掉。
fn clip(r: Rect, width: f32, height: f32) -> Option<Rect> {
    let x = r.x.max(0.0);
    let y = r.y.max(0.0);
    let w = (r.x + r.width).min(width) - x;
    let h = (r.y + r.height).min(height) - y;
    (w >= 8.0 && h >= 8.0).then_some(Rect {
        x,
        y,
        width: w,
        height: h,
    })
}

fn strip_subset(name: &str) -> &str {
    match name.split_once('+') {
        Some((prefix, rest)) if prefix.len() == 6 => rest,
        _ => name,
    }
}

/// 把页面（或其中一块）渲染成位图。`region` 单位 pt。
pub(crate) fn render(page: &PdfPage, region: Rect, scale: f32) -> Result<Bitmap> {
    let px = |v: f32| (v * scale).round() as i32;
    let (width, height) = (px(region.width).max(1), px(region.height).max(1));
    let full_w = px(page.width().value).max(1);
    let full_h = px(page.height().value).max(1);
    let mut bitmap = PdfBitmap::empty(width, height, PdfBitmapFormat::BGRA)?;
    // 整页尺寸渲染到小位图上，靠原点偏移选中区域
    let config = PdfRenderConfig::new()
        .set_fixed_size(full_w, full_h)
        .set_origin(-px(region.x), -px(region.y));
    page.render_into_bitmap_with_config(&mut bitmap, &config)?;
    Ok(Bitmap {
        width: width as u32,
        height: height as u32,
        rgba: bitmap.as_rgba_bytes(),
    })
}
