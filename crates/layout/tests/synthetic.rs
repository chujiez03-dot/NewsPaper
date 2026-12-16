//! 不依赖样张的最小版面：CI 上也能跑。版面尺寸和字体照着《华尔街日报》印刷版。

use duibao_contracts::common::Rect;
use duibao_contracts::page::{PageDocument, PageKind, TextBlock, TextLine, TextSource, TextSpan};
use duibao_layout::{Crop, Cropper, IssueMeta, Layout, analyze};

const COLUMNS: [f32; 3] = [10.0, 134.0, 257.0];
const WIDTH: f32 = 114.0;

struct NoCrop;

impl Cropper for NoCrop {
    fn crop(&mut self, _: &PageDocument, _: Rect, name: &str) -> Result<Crop, String> {
        Ok(Crop {
            path: format!("{name}.webp"),
            width_px: 1,
            height_px: 1,
        })
    }
}

fn line(text: &str, x: f32, y: f32, width: f32, font: &str, size: f32) -> TextLine {
    let rect = Rect {
        x,
        y,
        width,
        height: size,
    };
    TextLine {
        rect,
        spans: vec![TextSpan {
            text: text.into(),
            rect,
            font: font.into(),
            size_pt: size,
            color: "#000000".into(),
            rotation_deg: 0.0,
        }],
    }
}

/// 一栏正文，每行行距 9.7pt。
fn column(texts: &[String], x: f32, y: f32) -> Vec<TextLine> {
    texts
        .iter()
        .enumerate()
        .map(|(i, t)| line(t, x, y + 9.7 * i as f32, WIDTH, "ExchangeBook", 8.4))
        .collect()
}

/// `n` 行正文，最后一行以句号结束。
fn filler(word: &str, n: usize) -> Vec<String> {
    (1..=n)
        .map(|i| {
            let end = if i == n { "." } else { "" };
            format!("the {word} report went on and on{end}")
        })
        .collect()
}

fn page(index: u32, label: &str, lines: Vec<TextLine>) -> PageDocument {
    PageDocument {
        schema_version: 1,
        issue_date: "2026-01-02".into(),
        pdf_page_index: index,
        label: label.into(),
        spread_half: None,
        width_pt: 753.0,
        height_pt: 1507.8,
        kind: PageKind::News,
        text_source: TextSource::TextLayer,
        blocks: vec![TextBlock {
            id: "b1".into(),
            rect: Rect {
                x: 0.0,
                y: 0.0,
                width: 753.0,
                height: 1507.8,
            },
            lines,
        }],
        images: Vec::new(),
        thumbnail_path: String::new(),
        image_path: String::new(),
    }
}

fn run(pages: &[PageDocument]) -> Layout {
    let meta = IssueMeta {
        paper: "Test".into(),
        date: "2026-01-02".into(),
        weekend: false,
        volume: None,
        number: None,
    };
    analyze(&meta, pages, &mut NoCrop)
}

fn headline(text: &str, x: f32) -> TextLine {
    line(text, x, 80.0, 230.0, "EscrowBanner-Roman", 24.0)
}

#[test]
fn columns_hyphens_and_byline() {
    let mut first = filler("harbor", 14);
    first[13] = "the harbor report said the govern-".into();
    let mut second = vec!["ment would look at it again.".to_string()];
    second.extend(filler("harbor", 13));
    let mut lines = vec![headline("Harbor Plan Moves Ahead", COLUMNS[0])];
    lines.push(line("By Jane Doe", 10.0, 112.0, 60.0, "RetinaMedium", 8.0));
    lines.extend(column(&first, COLUMNS[0], 130.0));
    lines.extend(column(&second, COLUMNS[1], 130.0));

    let out = run(&[page(0, "A1", lines)]);

    assert_eq!(out.articles.len(), 1);
    let a = &out.articles[0];
    assert_eq!(a.title, "Harbor Plan Moves Ahead");
    assert_eq!(a.authors, ["Jane Doe"]);
    let text: Vec<&str> = a.paragraphs.iter().map(|p| p.text.as_str()).collect();
    assert!(text.concat().contains("government would look"), "{text:?}");
    assert_eq!(out.stats.assigned_lines, out.stats.body_lines);
}

#[test]
fn side_by_side_articles_stay_apart() {
    let mut lines = vec![
        line("Harbor Plan Moves", 10.0, 80.0, 108.0, "EscrowBanner", 16.0),
        line(
            "Orchard Sale Stalls",
            134.0,
            80.0,
            108.0,
            "EscrowBanner",
            16.0,
        ),
    ];
    lines.extend(column(&filler("harbor", 14), COLUMNS[0], 110.0));
    lines.extend(column(&filler("orchard", 14), COLUMNS[1], 110.0));

    let out = run(&[page(0, "A2", lines)]);

    assert_eq!(out.articles.len(), 2);
    for (a, own, other) in [
        (&out.articles[0], "harbor", "orchard"),
        (&out.articles[1], "orchard", "harbor"),
    ] {
        let text: String = a.paragraphs.iter().map(|p| p.text.as_str()).collect();
        assert!(text.contains(own) && !text.contains(other), "{}", a.title);
    }
}

#[test]
fn jump_is_stitched() {
    let mut start = filler("harbor", 14);
    start[13] = "the Harbor Authority then told".into();
    let mut one = vec![headline("Harbor Plan Moves Ahead", COLUMNS[0])];
    one.extend(column(&start, COLUMNS[0], 130.0));
    one.push(line(
        "Please turn to page A2",
        40.0,
        268.0,
        84.0,
        "ExchangeBook-Italic",
        8.4,
    ));
    let mut rest = vec!["reporters the Harbor Authority agreed.".to_string()];
    rest.extend(filler("harbor", 13));
    let mut two = vec![headline("Harbor Plan", COLUMNS[0])];
    two.push(line(
        "Continued from PageOne",
        10.0,
        116.0,
        84.0,
        "ExchangeBook-Italic",
        8.4,
    ));
    two.extend(column(&rest, COLUMNS[0], 130.0));

    let out = run(&[page(0, "A1", one), page(1, "A2", two)]);

    assert_eq!(out.articles.len(), 1);
    let a = &out.articles[0];
    let text: String = a.paragraphs.iter().map(|p| p.text.as_str()).collect();
    assert!(text.contains("then told reporters"), "{text}");
    assert!(a.regions.iter().any(|r| r.page_label == "A2"));
    assert!(!a.warnings.iter().any(|w| w == "jump_unmatched"));
}
