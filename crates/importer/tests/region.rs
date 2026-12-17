//! 框选取字的测试。PDF 和文字全部由代码现编，不用 fixtures；缺 pdfium.dll 时跳过。

use duibao_contracts::common::Rect;
use duibao_contracts::page::SpreadHalf;
use duibao_importer::{Importer, RegionTextKind};
use std::path::{Path, PathBuf};

/// 一行字：左边 x、基线离页顶的距离、字号、内容（不含括号）。
type Line = (f32, f32, f32, &'static str);
/// 一页：宽、高、各行。
type Page = (f32, f32, Vec<Line>);

/// 手写最小 PDF（Helvetica，不嵌字体）。
fn build_pdf(pages: &[Page]) -> Vec<u8> {
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        String::new(), // Pages，稍后填
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let mut kids = Vec::new();
    for (width, height, lines) in pages {
        let mut stream = String::new();
        for (x, top, size, text) in lines {
            stream += &format!(
                "BT /F1 {size} Tf 1 0 0 1 {x} {} Tm ({text}) Tj ET\n",
                height - top
            );
        }
        let page_id = objects.len() + 1;
        kids.push(format!("{page_id} 0 R"));
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            page_id + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        pages.len()
    );

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

fn setup(name: &str, pages: &[Page]) -> Option<(Importer, PathBuf)> {
    let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("pdfium");
    if !dll.join("pdfium.dll").exists() {
        eprintln!("跳过：缺 pdfium.dll");
        return None;
    }
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("region-{name}.pdf"));
    std::fs::write(&path, build_pdf(pages)).unwrap();
    Some((Importer::new(&dll).unwrap(), path))
}

const fn area(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// 一栏正文：两个段落，第二行末尾断词，段间空一行。
fn one_column() -> Vec<Page> {
    let lines: Vec<Line> = vec![
        (50.0, 100.0, 9.0, "The market opened higher on news of an inter-"),
        (50.0, 111.0, 9.0, "national trade deal, and traders"),
        (50.0, 122.0, 9.0, "kept buying through the day."),
        (50.0, 150.0, 9.0, "Analysts were more cautious about"),
        (50.0, 161.0, 9.0, "the weeks ahead."),
        (50.0, 400.0, 9.0, "Far away text."),
    ];
    vec![(300.0, 500.0, lines)]
}

#[test]
fn joins_lines_rejoins_words_and_keeps_paragraph_gap() {
    let Some((importer, pdf)) = setup("column", &one_column()) else {
        return;
    };
    let got = importer
        .text_in_region(&pdf, 0, None, area(40.0, 90.0, 220.0, 90.0))
        .unwrap();
    assert_eq!(got.kind, RegionTextKind::Text);
    assert_eq!(
        got.text,
        "The market opened higher on news of an international trade deal, and traders kept \
         buying through the day.\n\nAnalysts were more cautious about the weeks ahead."
    );
}

#[test]
fn only_characters_inside_the_box_are_taken() {
    let Some((importer, pdf)) = setup("inside", &one_column()) else {
        return;
    };
    // 只框住第一段后两行：第一行的字符中心在框外
    let got = importer
        .text_in_region(&pdf, 0, None, area(40.0, 106.0, 220.0, 24.0))
        .unwrap();
    assert_eq!(got.text, "national trade deal, and traders kept buying through the day.");
}

#[test]
fn empty_box_reports_empty() {
    let Some((importer, pdf)) = setup("empty", &one_column()) else {
        return;
    };
    let got = importer
        .text_in_region(&pdf, 0, None, area(10.0, 250.0, 100.0, 60.0))
        .unwrap();
    assert_eq!(got.kind, RegionTextKind::Empty);
    assert_eq!(got.text, "");
}

#[test]
fn two_columns_follow_each_column() {
    // 内容流按栏写：先左栏后右栏，和报纸的文字层一致
    let lines: Vec<Line> = vec![
        (30.0, 100.0, 9.0, "Left column opens here"),
        (30.0, 111.0, 9.0, "and ends right here."),
        (180.0, 100.0, 9.0, "Right column starts here"),
        (180.0, 111.0, 9.0, "and then it ends."),
    ];
    let Some((importer, pdf)) = setup("columns", &[(340.0, 300.0, lines)]) else {
        return;
    };
    let both = importer
        .text_in_region(&pdf, 0, None, area(20.0, 90.0, 300.0, 40.0))
        .unwrap();
    assert_eq!(
        both.text,
        "Left column opens here and ends right here.\n\nRight column starts here and then it ends."
    );
    let right = importer
        .text_in_region(&pdf, 0, None, area(170.0, 90.0, 150.0, 40.0))
        .unwrap();
    assert_eq!(right.text, "Right column starts here and then it ends.");
}

#[test]
fn spread_pages_are_located_and_read_by_half() {
    let pages: Vec<Page> = vec![
        (300.0, 400.0, vec![(50.0, 100.0, 9.0, "Single page text")]),
        (
            600.0,
            400.0,
            vec![
                (50.0, 100.0, 9.0, "Spread left side"),
                (350.0, 100.0, 9.0, "Spread right side"),
            ],
        ),
    ];
    let Some((importer, pdf)) = setup("spread", &pages) else {
        return;
    };
    assert_eq!(importer.locate_page(&pdf, 0).unwrap(), Some((0, None)));
    assert_eq!(
        importer.locate_page(&pdf, 1).unwrap(),
        Some((1, Some(SpreadHalf::Left)))
    );
    assert_eq!(
        importer.locate_page(&pdf, 2).unwrap(),
        Some((1, Some(SpreadHalf::Right)))
    );
    assert_eq!(importer.locate_page(&pdf, 3).unwrap(), None);

    // 右半页的坐标从半页左边算起：整页 x=350 在半页里是 50
    let whole = area(0.0, 80.0, 300.0, 40.0);
    let right = importer
        .text_in_region(&pdf, 1, Some(SpreadHalf::Right), whole)
        .unwrap();
    assert_eq!(right.text, "Spread right side");
    let left = importer
        .text_in_region(&pdf, 1, Some(SpreadHalf::Left), whole)
        .unwrap();
    assert_eq!(left.text, "Spread left side");
}

#[test]
fn page_out_of_range_is_an_error_not_a_panic() {
    let Some((importer, pdf)) = setup("range", &one_column()) else {
        return;
    };
    assert!(importer.text_in_region(&pdf, 5, None, area(0.0, 0.0, 10.0, 10.0)).is_err());
}

/// 只有一张图、没有文字层的页面（像扫描件）：把 `source` 第一页渲染成图再嵌进新 PDF。
/// 页面大小 = 图片像素 / 3，所以坐标（pt）和原页面一致。
fn scanned_copy(importer: &Importer, source: &Path, name: &str, page: (f32, f32)) -> PathBuf {
    const DPI: f32 = 216.0;
    let whole = area(0.0, 0.0, page.0, page.1);
    let bitmap = importer.render_region(source, 0, None, whole, DPI).unwrap();
    let rgb: Vec<u8> = bitmap
        .rgba
        .chunks_exact(4)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let content = format!("q {} 0 0 {} 0 0 cm /Im1 Do Q", page.0, page.1);
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
             /Resources << /XObject << /Im1 5 0 R >> >> /Contents 4 0 R >>",
            page.0, page.1
        )
        .into_bytes(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).into_bytes(),
        [
            format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB \
                 /BitsPerComponent 8 /Length {} >>\nstream\n",
                bitmap.width,
                bitmap.height,
                rgb.len()
            )
            .into_bytes(),
            rgb,
            b"\nendstream".to_vec(),
        ]
        .concat(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("region-{name}.pdf"));
    std::fs::write(&path, out).unwrap();
    path
}

fn scanned_page() -> Vec<Page> {
    let lines: Vec<Line> = vec![
        (30.0, 60.0, 14.0, "The market opened higher on news of"),
        (30.0, 80.0, 14.0, "an international trade deal today."),
    ];
    vec![(360.0, 200.0, lines)]
}

#[test]
fn text_layer_wins_over_ocr() {
    use duibao_importer::RegionSource;
    let Some((importer, pdf)) = setup("layer-first", &one_column()) else {
        return;
    };
    let got = importer
        .text_in_region(&pdf, 0, None, area(40.0, 90.0, 220.0, 90.0))
        .unwrap();
    assert_eq!(got.source, RegionSource::TextLayer);
}

#[test]
fn image_only_page_falls_back_to_ocr() {
    use duibao_importer::RegionSource;
    let Some((importer, source)) = setup("scan-source", &scanned_page()) else {
        return;
    };
    let scan = scanned_copy(&importer, &source, "scan", (360.0, 200.0));
    let got = importer
        .text_in_region(&scan, 0, None, area(20.0, 40.0, 320.0, 60.0))
        .unwrap();
    if got.kind == RegionTextKind::OcrUnavailable {
        eprintln!("跳过：这台电脑没有英文文字识别");
        return;
    }
    assert_eq!(got.source, RegionSource::Ocr);
    assert_eq!(got.kind, RegionTextKind::Text);
    let lower = got.text.to_lowercase();
    assert!(lower.contains("market") && lower.contains("trade"), "识别结果：{}", got.text);
}

#[test]
fn blank_area_of_an_image_page_is_empty_without_ocr() {
    let Some((importer, source)) = setup("blank-source", &scanned_page()) else {
        return;
    };
    let scan = scanned_copy(&importer, &source, "blank", (360.0, 200.0));
    // 页面下方没有字：不能误报成「没装识别语言」
    let got = importer
        .text_in_region(&scan, 0, None, area(20.0, 140.0, 300.0, 50.0))
        .unwrap();
    assert_eq!(got.kind, RegionTextKind::Empty);
}
