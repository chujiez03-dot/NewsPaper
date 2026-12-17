//! 不依赖样张的最小版面：CI 上也能跑。版面尺寸和字体照着《华尔街日报》印刷版。

use duibao_contracts::article::ParagraphKind;
use duibao_contracts::common::Rect;
use duibao_contracts::page::{
    ImageRegion, PageDocument, PageKind, TextBlock, TextLine, TextSource, TextSpan,
};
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

fn photo(id: &str, x: f32, y: f32) -> ImageRegion {
    ImageRegion {
        id: id.into(),
        rect: Rect {
            x,
            y,
            width: WIDTH,
            height: 80.0,
        },
    }
}

#[test]
fn shared_caption_is_kept_whole_once() {
    let mut lines = vec![
        headline("The Changing Shore", COLUMNS[0]),
        line(
            "On the left, the old pier.",
            COLUMNS[0],
            196.0,
            220.0,
            "Sans",
            8.4,
        ),
        line(
            "On the right, the new one.",
            COLUMNS[0],
            206.0,
            180.0,
            "Sans",
            8.4,
        ),
    ];
    lines.extend(column(&filler("harbor", 14), COLUMNS[0], 235.0));
    let mut p = page(0, "X1", lines);
    p.images = vec![
        photo("left", COLUMNS[0], 112.0),
        photo("right", COLUMNS[1], 112.0),
    ];
    let out = run(&[p]);
    let photos = &out.articles[0].figures;
    assert_eq!(photos.len(), 2);
    let captions: Vec<_> = photos.iter().filter_map(|f| f.caption.as_deref()).collect();
    assert_eq!(
        captions,
        ["On the left, the old pier. On the right, the new one."]
    );
}

#[test]
fn photo_rows_above_a_headline_share_one_caption_and_credit() {
    let x = COLUMNS[0];
    let mut credit = line("J. DOE", x + WIDTH + 2.0, 100.0, 5.0, "Sans", 8.0);
    credit.spans[0].rotation_deg = 90.0;
    credit.spans[0].rect.height = 140.0;
    let mut lines = vec![
        credit,
        line("The docks, then and now.", x, 256.0, WIDTH, "Sans", 8.4),
        line("A City at Sea", x, 280.0, WIDTH, "Display", 21.0),
    ];
    lines.extend(column(&filler("harbor", 14), x, 320.0));
    let mut p = page(0, "X1", lines);
    p.images = vec![photo("top", x, 80.0), photo("bottom", x, 172.0)];
    let out = run(&[p]);
    let photos = &out.articles[0].figures;
    assert_eq!(photos.len(), 2);
    assert_eq!(photos.iter().filter(|f| f.caption.is_some()).count(), 1);
    assert_eq!(photos.iter().filter(|f| f.credit.is_some()).count(), 1);
}

#[test]
fn separate_promo_does_not_belong_to_article_above() {
    let mut lines = vec![headline("Harbor Plan Advances", COLUMNS[0])];
    lines.extend(column(&filler("harbor", 14), COLUMNS[0], 120.0));
    lines.push(line(
        "Inside the Studio",
        20.0,
        280.0,
        92.0,
        "SansBold",
        11.0,
    ));
    lines.push(line(
        "A tour of the workshop.",
        COLUMNS[0],
        389.0,
        WIDTH,
        "Sans",
        8.4,
    ));
    let mut credit = line("J. DOE", 126.0, 350.0, 5.0, "Sans", 8.0);
    credit.spans[0].rotation_deg = 90.0;
    lines.push(credit);
    let mut p = page(0, "X1", lines);
    p.images.push(photo("promo", COLUMNS[0], 305.0));

    let out = run(&[p]);
    assert_eq!(out.articles.len(), 1);
    assert!(out.articles[0].figures.is_empty());
}

#[test]
fn same_size_short_headline_and_in_column_subhead() {
    let [left, _, right] = COLUMNS;
    let subhead = "How the Plan Changed";
    let brief = "A New Route Opens";
    let mut lines = vec![
        headline("Changes at the Harbor", left),
        line(subhead, left, 278.0, WIDTH, "Display-Bold", 12.6),
        line(brief, right, 80.0, WIDTH, "Display-Bold", 12.6),
    ];
    lines.extend(column(&filler("harbor", 14), left, 130.0));
    lines.extend(column(&filler("boats", 14), left, 296.0));
    lines.extend(column(&filler("route", 14), right, 100.0));
    let out = run(&[page(0, "X1", lines)]);
    assert_eq!(out.articles.len(), 2);
    assert!(out.articles.iter().any(|a| a.title == brief));
    assert!(
        out.articles[0]
            .paragraphs
            .iter()
            .any(|p| p.kind == ParagraphKind::Subhead && p.text == subhead)
    );
}

#[test]
fn wide_drop_cap_preserves_a_real_indent_and_the_short_line_below() {
    let x = COLUMNS[0];
    let mut lines = vec![
        headline("A Walk on the Pier", x),
        line("M", x, 130.0, 60.0, "Display", 53.0),
    ];
    for (i, text) in [
        "orning",
        "came early.",
        "The boats",
        "sailed",
        "past",
        "the pier.",
    ]
    .iter()
    .enumerate()
    {
        let (left, width) = match i {
            2 => (82.0, 42.0),
            5 => (x, 74.0),
            _ => (72.0, 52.0),
        };
        lines.push(line(
            text,
            left,
            130.0 + 9.7 * i as f32,
            width,
            "ExchangeBook",
            8.4,
        ));
    }
    lines.extend(column(&filler("harbor", 14), x, 188.2));

    let out = run(&[page(0, "X1", lines)]);
    let paragraphs = &out.articles[0].paragraphs;
    assert_eq!(paragraphs[0].text, "Morning came early.");
    assert!(
        paragraphs[1]
            .text
            .starts_with("The boats sailed past the pier.")
    );
    assert_eq!(paragraphs[1].regions.len(), 1);
    assert_eq!(paragraphs[1].regions[0].rect.x, x);
}

#[test]
fn questions_at_column_edges_stay_with_their_answers() {
    let [x, y, z] = COLUMNS;
    let mut lines = vec![headline("Life on the Water", x)];
    lines.extend(column(&filler("harbor", 14), x, 130.0));
    lines.push(line("What did you", y, 130.0, 80.0, "SansBold", 8.4));
    lines.push(line("do first?", y, 139.7, 40.0, "SansBold", 8.4));
    lines.extend(column(&["We went fishing.".into()], y, 149.4));
    lines.push(line("And then?", y, 170.0, 47.0, "SansBold", 8.4));
    lines.extend(column(&["We sailed home.".into()], z, 130.0));

    let out = run(&[page(0, "X1", lines)]);
    let text: Vec<_> = out.articles[0]
        .paragraphs
        .iter()
        .map(|p| p.text.as_str())
        .collect();
    assert!(text.ends_with(&[
        "What did you do first?",
        "We went fishing.",
        "And then?",
        "We sailed home."
    ]));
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

fn opening(x: f32, title: &str, end: &str, to: Option<&str>) -> Vec<TextLine> {
    let mut start = filler("harbor", 14);
    start[13] = end.into();
    let mut lines = vec![headline(title, x)];
    lines.extend(column(&start, x, 130.0));
    if let Some(to) = to {
        lines.push(line(to, x + 30.0, 268.0, 84.0, "ExchangeBook-Italic", 8.4));
    }
    lines
}

fn continuation(title: &str, from: Option<&str>, first: &str) -> Vec<TextLine> {
    let x = COLUMNS[0];
    let mut lines = vec![headline(title, x)];
    if let Some(from) = from {
        lines.push(line(from, x, 116.0, 84.0, "ExchangeBook-Italic", 8.4));
    }
    let mut rest = vec![first.to_string()];
    rest.extend(filler("harbor", 13));
    lines.extend(column(&rest, x, 130.0));
    lines
}

fn jump(to: Option<&str>, from: Option<&str>, end: &str, next_title: &str) -> Layout {
    let one = opening(COLUMNS[0], "Harbor Plan Moves Ahead", end, to);
    let two = continuation(next_title, from, "reporters the Harbor Authority agreed.");
    run(&[page(0, "A1", one), page(1, "A2", two)])
}

#[test]
fn jump_is_stitched() {
    let out = jump(
        Some("Please turn to page A2"),
        Some("Continued from PageOne"),
        "the Harbor Authority then told",
        "Harbor Plan",
    );
    assert_eq!(out.articles.len(), 1);
    let a = &out.articles[0];
    let text: String = a.paragraphs.iter().map(|p| p.text.as_str()).collect();
    assert!(text.contains("then told reporters"), "{text}");
    assert!(a.regions.iter().any(|r| r.page_label == "A2"));
    assert!(!a.warnings.iter().any(|w| w == "jump_unmatched"));
}

#[test]
fn jump_with_a_new_title_and_either_marker_missing() {
    let to = Some("Please turn to the next page");
    let from = Some("Continued from the prior page");
    for (to, from) in [(to, from), (None, from), (to, None)] {
        let out = jump(to, from, "a local official told", "New Route Wins Approval");
        assert_eq!(out.articles.len(), 1, "{to:?} / {from:?}");
        let a = &out.articles[0];
        assert_eq!(a.title, "Harbor Plan Moves Ahead");
        assert!(
            a.paragraphs
                .iter()
                .any(|p| p.text.contains("official told reporters"))
        );
        assert!(!a.warnings.iter().any(|w| w == "jump_unmatched"));
    }
}

#[test]
fn single_marker_accepts_a_quoted_clause_or_initials() {
    for (end, first) in [
        ("“The port will stay open,”", "said the director."),
        ("The plan would affect several", "E.U. ports."),
    ] {
        let one = opening(COLUMNS[0], "Ships Await a Decision", end, None);
        let two = continuation(
            "Routes Remain Open",
            Some("Continued from the prior page"),
            first,
        );
        let out = run(&[page(0, "X1", one), page(1, "X2", two)]);
        assert_eq!(out.articles.len(), 1);
        assert!(
            out.articles[0]
                .paragraphs
                .iter()
                .any(|p| p.text.contains(&format!("{end} {first}")))
        );
    }
}

#[test]
fn matching_titles_cannot_override_conflicting_pages_or_a_missing_link() {
    let to = Some("Please turn to page A2");
    let from = Some("Continued from page A1");
    for (to, from, end) in [
        (to, Some("Continued from page B1"), "a local official told"),
        (
            Some("Please turn to page B2"),
            from,
            "a local official told",
        ),
        (to, None, "The meeting ended."),
        (None, from, "The meeting ended."),
        (None, None, "a local official told"),
    ] {
        let out = jump(to, from, end, "Harbor Plan Moves Ahead");
        assert_eq!(out.articles.len(), 2, "{to:?} / {from:?}");
        for (a, marker) in out.articles.iter().zip([to, from]) {
            assert_eq!(
                a.warnings.iter().any(|w| w == "jump_unmatched"),
                marker.is_some()
            );
        }
    }
}

#[test]
fn a_long_untitled_block_alone_is_not_a_sentence_link() {
    let one = opening(
        COLUMNS[0],
        "New Route Wins Approval",
        "The meeting ended.",
        Some("Please turn to the next page"),
    );
    let two = column(&filler("unrelated", 64), COLUMNS[0], 130.0);
    let out = run(&[page(0, "X1", one), page(1, "X2", two)]);
    let a = &out.articles[0];
    assert!(a.regions.iter().all(|r| r.page_label == "X1"));
    assert!(a.warnings.iter().any(|w| w == "jump_unmatched"));
}

#[test]
fn body_evidence_precedes_title_overlap_in_a_tie_on_pages() {
    let to = Some("Please turn to page A2");
    let shared = "Harbor Authority Considers Port Expansion";
    let changed = "New Route Wins Approval";
    for (end, expected) in [
        ("the Harbor Authority told", changed),
        ("the company then told", shared),
    ] {
        let mut one = opening(COLUMNS[0], changed, end, to);
        one.extend(opening(COLUMNS[2], shared, "the company then told", to));
        let two = continuation(
            shared,
            Some("Continued from page A1"),
            "reporters the Harbor Authority agreed.",
        );
        let out = run(&[page(0, "A1", one), page(1, "A2", two)]);
        assert_eq!(out.articles.len(), 2);
        let matched = out
            .articles
            .iter()
            .find(|a| a.regions.iter().any(|r| r.page_label == "A2"))
            .unwrap();
        assert_eq!(matched.title, expected);
    }
}

#[test]
fn quoted_pull_quote_under_a_headline_is_not_a_headline() {
    let [left, middle, right] = COLUMNS;
    let quote = "‘A Sign of Trouble at the Harbor’";
    let mut lines = vec![
        line("Harbor Plans Stir a Fight", left, 80.0, 600.0, "EscrowBanner-Roman", 24.0),
        line(quote, middle, 200.0, WIDTH, "Display-Bold", 12.6),
    ];
    lines.extend(column(&filler("harbor", 14), left, 130.0));
    lines.extend(column(&filler("route", 8), middle, 216.0));
    lines.extend(column(&filler("quay", 14), right, 130.0));
    let out = run(&[page(0, "X1", lines)]);
    assert_eq!(out.articles.len(), 1);
    assert_eq!(out.articles[0].title, "Harbor Plans Stir a Fight");
    assert!(out.articles[0].paragraphs.iter().all(|p| p.text != quote));
}

fn clue_page(with_markers: bool) -> Layout {
    let [left, right, _] = COLUMNS;
    let clues: Vec<String> = (1..=14)
        .map(|n| format!("harbor ranked {n} among the {} biggest firms in {}{}", n + 20, n + 40, if n == 14 { "." } else { "" }))
        .collect();
    let mut lines = vec![
        line("Harbor Plan Moves", left, 80.0, 108.0, "EscrowBanner", 16.0),
        line("Daily Puzzle Corner", right, 80.0, 108.0, "EscrowBanner", 16.0),
    ];
    if with_markers {
        lines.push(line("Across", right, 99.0, WIDTH, "ExchangeBook", 8.4));
        lines.push(line("Down", right, 108.0, WIDTH, "ExchangeBook", 8.4));
    }
    lines.extend(column(&filler("harbor", 14), left, 110.0));
    lines.extend(column(&clues, right, 110.0));
    run(&[page(0, "X1", lines)])
}

#[test]
fn numbered_clue_list_with_puzzle_markers_is_not_an_article() {
    let out = clue_page(true);
    assert_eq!(out.articles.len(), 1);
    assert_eq!(out.articles[0].title, "Harbor Plan Moves");
}

#[test]
fn number_heavy_article_without_puzzle_markers_is_kept() {
    // 榜单、数据表之类数字很多的文章，没有 Across / Down 就不能删
    let out = clue_page(false);
    assert_eq!(out.articles.len(), 2);
}

/// 右栏上方一篇文章，正下方紧接着填字模块（标题、Across、Down、题号列表）。
fn page_with_puzzle() -> Layout {
    let mut lines = vec![
        line("Harbor Plan Moves", 10.0, 80.0, 108.0, "EscrowBanner", 16.0),
        line("Orchard Sale Stalls", 400.0, 80.0, 108.0, "EscrowBanner", 16.0),
        line(
            "The Daily Puzzle | Edited by Nobody",
            400.0,
            249.0,
            200.0,
            "RetinaBold",
            12.6,
        ),
    ];
    lines.push(line("Across", 400.0, 266.0, 27.0, "RetinaBold", 9.0));
    lines.push(line("Down", 520.0, 266.0, 23.0, "RetinaBold", 9.0));
    for n in 0..14u32 {
        let text = format!("Spill {} the beans {} lead the way.", n + 1, n + 20);
        let y = 278.0 + 9.7 * n as f32;
        lines.push(line(&text, 400.0, y, 110.0, "RetinaLight", 9.0));
    }
    // 这一版的正文用 RetinaLight，题号列表（9 pt）和正文字号字体都很接近
    let body = |texts: &[String], x: f32, y: f32| -> Vec<TextLine> {
        let at = |(i, t): (usize, &String)| line(t, x, y + 9.7 * i as f32, WIDTH, "RetinaLight", 8.4);
        texts.iter().enumerate().map(at).collect()
    };
    lines.extend(body(&filler("harbor", 30), COLUMNS[0], 110.0));
    lines.extend(body(&filler("orchard", 14), 400.0, 110.0));
    run(&[page(0, "X1", lines)])
}

#[test]
fn puzzle_module_is_cut_out_and_not_merged_into_the_article_above() {
    let out = page_with_puzzle();
    let titles: Vec<&str> = out.articles.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["Harbor Plan Moves", "Orchard Sale Stalls"]);
    for a in &out.articles {
        let text: String = a.paragraphs.iter().map(|p| p.text.as_str()).collect();
        assert!(!text.contains("beans"), "{}", a.title);
    }
    // 题号列表的 14 行不算正文行（30 + 14 行文章正文）
    assert_eq!(out.stats.body_lines, 44);
}

#[test]
fn small_print_table_below_an_article_stays_out_of_it() {
    let [left, _, right] = COLUMNS;
    let mut lines = vec![headline("Changes at the Harbor", left)];
    lines.extend(column(&filler("harbor", 14), left, 130.0));
    lines.extend(column(&filler("boats", 14), right, 130.0));
    // 版下半是 5 pt 的行情表
    for row in 0..30 {
        for (col, x) in COLUMNS.iter().enumerate() {
            let text = format!("QWZ{col} 12{row}.45 -0.{row}7 3{row}");
            lines.push(line(&text, *x, 400.0 + 6.0 * row as f32, 100.0, "DJ5RetinaNr-Light", 5.0));
        }
    }
    let out = run(&[page(0, "B4", lines)]);
    assert_eq!(out.articles.len(), 1);
    let text: String = out.articles[0].paragraphs.iter().map(|p| p.text.as_str()).collect();
    assert!(!text.contains("QWZ"));
}
