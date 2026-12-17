//! 用 fixtures/ 里的两期样张做集成测试；缺 PDF 或 pdfium.dll 时跳过。

use duibao_contracts::common::Rect;
use duibao_contracts::page::{PageDocument, PageKind, SpreadHalf, TextSource};
use duibao_importer::{ImportResult, Importer};
use std::path::{Path, PathBuf};

fn setup(date: &str) -> Option<(Importer, PathBuf, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pdf = root.join(format!(
        "../../fixtures/wallstreetjournal_{date}_TheWallStreetJournal.pdf"
    ));
    let dll = root.join("pdfium");
    if !pdf.exists() || !dll.join("pdfium.dll").exists() {
        eprintln!("跳过：缺样张或 pdfium.dll");
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(date);
    let _ = std::fs::remove_dir_all(&out);
    Some((Importer::new(&dll).unwrap(), pdf, out))
}

/// 读仓库根目录下的本地文件；不存在返回 None。
fn root_file(rel: &str) -> Option<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(rel)).ok()
}

fn labels(result: &ImportResult, kind: PageKind) -> Vec<&str> {
    let of_kind = result.pages.iter().filter(|p| p.kind == kind);
    of_kind.map(|p| p.label.as_str()).collect()
}

fn text(page: &PageDocument) -> String {
    let lines = page.blocks.iter().flat_map(|b| &b.lines);
    lines
        .flat_map(|l| &l.spans)
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// WebP 的像素宽度（有损格式的 VP8 帧头）。
fn webp_width(path: &Path) -> u16 {
    let data = std::fs::read(path).unwrap();
    assert_eq!(&data[12..16], b"VP8 ");
    u16::from_le_bytes([data[26], data[27]]) & 0x3fff
}

fn check_common(result: &ImportResult, out: &Path) {
    let mut seen = std::collections::HashSet::new();
    for p in &result.pages {
        assert!(seen.insert(&p.label), "版号重复：{}", p.label);
        assert!(!p.label.starts_with('P'), "版号没读出：{}", p.label);
        assert!(out.join(&p.image_path).exists(), "缺页面图：{}", p.label);
        assert_eq!(webp_width(&out.join(&p.thumbnail_path)), 300, "{}", p.label);
    }
}

#[test]
fn weekday_issue() {
    let Some((importer, pdf, out)) = setup("20261216") else {
        return;
    };
    let mut steps = Vec::new();
    let result = importer
        .import(&pdf, &out, &mut |p| steps.push((p.done, p.total)))
        .unwrap();

    assert_eq!(result.info.date, "2026-12-16");
    assert!(!result.info.weekend);
    assert_eq!(result.info.volume.as_deref(), Some("CCLXXXVIII"));
    assert_eq!(result.info.number.as_deref(), Some("142"));
    assert_eq!(result.pages.len(), 32);
    assert_eq!((steps.len(), steps.last()), (32, Some(&(32, 32))));
    assert_eq!(
        labels(&result, PageKind::Ad),
        ["A5", "A11", "A18", "B5", "B10", "B14"]
    );
    assert_eq!(labels(&result, PageKind::Data), ["B7", "B8", "B9", "B11"]);
    check_common(&result, &out);

    let front = &result.pages[0];
    assert_eq!(front.label, "A1");
    assert!(text(front).contains("The Dow Jones"), "词间空格丢失");
    let spans: Vec<_> = front
        .blocks
        .iter()
        .flat_map(|b| &b.lines)
        .flat_map(|l| &l.spans)
        .collect();
    assert!(spans.iter().any(|s| s.font == "ExchangeBook"));
    assert!(spans.iter().any(|s| s.rotation_deg == 315.0), "水印角度");

    // A5 的文字层是乱码：有英文识别语言时走 OCR
    let ad = &result.pages[4];
    match ad.text_source {
        TextSource::Ocr => {
            // 期望的广告主名称是样张内容，不进仓库：放在本地 fixtures/private/ 里，没有就不查
            let want = root_file("fixtures/private/ocr_ad_20261216.txt");
            if let Some(want) = want {
                assert!(text(ad).contains(want.trim()), "OCR 没认出广告主");
            }
        }
        other => assert_eq!(other, TextSource::None),
    }

    let crop = importer
        .render_region(&pdf, 0, None, front.images[0].rect, 150.0)
        .unwrap();
    let expected = (front.images[0].rect.width * 150.0 / 72.0).round() as u32;
    assert_eq!(crop.width, expected);
    assert_eq!(crop.rgba.len(), (crop.width * crop.height * 4) as usize);
    assert!(
        crop.rgba.chunks(4).any(|px| px[0] != px[2]),
        "应裁到彩色照片"
    );
}

#[test]
fn weekend_issue() {
    let Some((importer, pdf, out)) = setup("20261212") else {
        return;
    };
    let result = importer.import(&pdf, &out, &mut |_| {}).unwrap();

    assert_eq!(result.info.date, "2026-12-12");
    assert!(result.info.weekend);
    assert_eq!(result.pages.len(), 60);
    // B9 是行情表加整篇文章的混合页，按新闻页处理（见 classify.rs 的 DATA_BODY_MAX）
    assert_eq!(labels(&result, PageKind::Data), ["B6", "B7", "B8"]);
    assert_eq!(labels(&result, PageKind::Other), ["C7"]);
    check_common(&result, &out);

    let spread: Vec<_> = result
        .pages
        .iter()
        .filter(|p| p.spread_half.is_some())
        .map(|p| (p.label.as_str(), p.pdf_page_index, p.spread_half.unwrap()))
        .collect();
    assert_eq!(
        spread,
        [("R6", 53, SpreadHalf::Left), ("R7", 53, SpreadHalf::Right)]
    );
    for p in result.pages.iter().filter(|p| p.spread_half.is_some()) {
        assert!((p.width_pt - result.pages[0].width_pt).abs() < 30.0);
        let inside = |r: &Rect| r.x > -20.0 && r.x + r.width < p.width_pt + 20.0;
        assert!(p.images.iter().all(|i| inside(&i.rect)), "{}", p.label);
    }
}
