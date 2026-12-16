//! Windows 自带 OCR 兜底。系统没装英文识别语言时返回 None。

use crate::Bitmap;
use duibao_contracts::page::TextLine;

/// `scale`：位图像素 / pt。
#[cfg(windows)]
pub(crate) fn recognize(bitmap: &Bitmap, scale: f32) -> Option<Vec<TextLine>> {
    use crate::text::union;
    use duibao_contracts::common::Rect;
    use duibao_contracts::page::TextSpan;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::core::HSTRING;

    let run = || -> windows::core::Result<Vec<TextLine>> {
        let language = Language::CreateLanguage(&HSTRING::from("en-US"))?;
        let engine = OcrEngine::TryCreateFromLanguage(&language)?;
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bitmap.rgba)?;
        let image = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Rgba8,
            bitmap.width as i32,
            bitmap.height as i32,
        )?;
        let mut lines = Vec::new();
        for line in engine.RecognizeAsync(&image)?.join()?.Lines()? {
            let mut words = Vec::new();
            let mut rect: Option<Rect> = None;
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                let r = Rect {
                    x: r.X / scale,
                    y: r.Y / scale,
                    width: r.Width / scale,
                    height: r.Height / scale,
                };
                rect = Some(rect.map_or(r, |a| union(a, r)));
                words.push(word.Text()?.to_string_lossy());
            }
            let Some(rect) = rect else { continue };
            lines.push(TextLine {
                rect,
                spans: vec![TextSpan {
                    text: words.join(" "),
                    rect,
                    // OCR 拿不到字体和颜色，字号按行高估计
                    font: String::new(),
                    size_pt: (rect.height * 10.0).round() / 10.0,
                    color: "#000000".into(),
                    rotation_deg: 0.0,
                }],
            });
        }
        Ok(lines)
    };
    run().ok()
}

#[cfg(not(windows))]
pub(crate) fn recognize(_: &Bitmap, _: f32) -> Option<Vec<TextLine>> {
    None
}

/// OCR 能接受的最大边长。
#[cfg(windows)]
pub(crate) fn max_dimension() -> u32 {
    windows::Media::Ocr::OcrEngine::MaxImageDimension().unwrap_or(2600)
}

#[cfg(not(windows))]
pub(crate) fn max_dimension() -> u32 {
    2600
}
