//! 两期样张的回归测试：对照 fixtures/golden/<日期>.txt 里的人工标注打分。
//! 缺样张、pdfium.dll 或标注时跳过。
//!
//! 页面对象缓存在 target/tmp/layout-cache/；importer 改过后设 LAYOUT_REIMPORT=1。
//! 报告：target/layout-report/<日期>/index.html

use duibao_contracts::article::{Article, FigureKind, ParagraphKind};
use duibao_contracts::common::Rect;
use duibao_contracts::page::PageDocument;
use duibao_layout::{Crop, Cropper, IssueMeta, Layout, analyze};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};

const TARGET: f32 = 0.95;

struct FakeCropper;

impl Cropper for FakeCropper {
    fn crop(&mut self, _: &PageDocument, rect: Rect, name: &str) -> Result<Crop, String> {
        Ok(Crop {
            path: format!("插图/{name}.webp"),
            width_px: (rect.width * 2.0) as u32,
            height_px: (rect.height * 2.0) as u32,
        })
    }
}

#[derive(Default)]
struct Gold {
    title: String,
    optional: bool,
    pages: BTreeSet<String>,
    start: String,
    end: Option<String>,
    anchors: Vec<String>,
}

fn parse_gold(text: &str) -> Vec<Gold> {
    let mut out: Vec<Gold> = Vec::new();
    let mut current = 0;
    for line in text.lines() {
        let Some((tag, rest)) = line.split_once(' ') else {
            continue;
        };
        let rest = rest.trim();
        match tag {
            "T" | "O" => {
                current = out.len();
                out.push(Gold {
                    title: rest.to_string(),
                    optional: tag == "O",
                    ..Gold::default()
                });
            }
            "+" => {
                current = out
                    .iter()
                    .position(|g| g.title == rest)
                    .unwrap_or_else(|| panic!("标注里找不到续标的标题：{rest}"));
            }
            "P" => out[current]
                .pages
                .extend(rest.split_whitespace().map(str::to_string)),
            "S" => out[current].start = norm(rest),
            "E" => out[current].end = Some(norm(rest)),
            "A" => out[current].anchors.push(norm(rest)),
            _ => {}
        }
    }
    out
}

/// 只比字母和数字，忽略大小写、空格、标点和断词。
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn body(a: &Article) -> String {
    let mut out = String::new();
    for p in &a.paragraphs {
        out.push_str(&norm(&p.text));
    }
    out
}

fn pages(a: &Article) -> BTreeSet<String> {
    let regions = a.paragraphs.iter().flat_map(|p| &p.regions);
    regions.map(|r| r.page_label.clone()).collect()
}

/// 不完整的原因；空表示完整。
fn check(gold: &Gold, articles: &[Article]) -> Vec<String> {
    let title = norm(&gold.title);
    let found: Vec<&Article> = articles
        .iter()
        .filter(|a| norm(&a.title) == title)
        .collect();
    let article = match found.as_slice() {
        [one] => *one,
        [] => {
            // 标题没对上时，指出正文落在哪篇里
            let near = articles.iter().find(|a| body(a).contains(&gold.start));
            return vec![match near {
                Some(a) => format!("标题没对上（开头在《{}》{}里）", a.title, a.page_label),
                None => "没有这篇".into(),
            }];
        }
        _ => return vec![format!("标题重复 {} 篇", found.len())],
    };
    let text: Vec<char> = body(article).chars().collect();
    let take = |range: &[char]| range.iter().collect::<String>();
    let mut bad = Vec::new();
    let head = take(&text[..text.len().min(gold.start.chars().count() + 60)]);
    if !head.contains(&gold.start) {
        let got: String = article.paragraphs[0].text.chars().take(50).collect();
        bad.push(format!("开头不符（实际：{got}）"));
    }
    if let Some(end) = &gold.end {
        let from = text.len().saturating_sub(end.chars().count() + 200);
        if !take(&text[from..]).contains(end) {
            let last = &article.paragraphs.last().unwrap().text;
            let skip = last.chars().count().saturating_sub(50);
            let got: String = last.chars().skip(skip).collect();
            bad.push(format!("结尾不符（实际：{got}）"));
        }
    }
    let got = pages(article);
    if !gold.pages.is_empty() && got != gold.pages {
        bad.push(format!("版号 {got:?}，应为 {:?}", gold.pages));
    }
    let whole = take(&text);
    let mut from = 0;
    for a in &gold.anchors {
        match whole[from..].find(a) {
            Some(i) => from += i + a.len(),
            None if whole.contains(a) => bad.push(format!("栏序错：{a}")),
            None => bad.push(format!("缺栏：{a}")),
        }
    }
    if article.warnings.iter().any(|w| w == "broken_sentence") {
        bad.push("有断句".into());
    }
    bad
}

struct Sample {
    meta: IssueMeta,
    pages: Vec<PageDocument>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(date: &str) -> Option<Sample> {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let cache = tmp.join(format!("layout-cache/{date}.json"));
    let reimport = std::env::var_os("LAYOUT_REIMPORT").is_some();
    let json: serde_json::Value = match std::fs::read(&cache) {
        Ok(data) if !reimport => serde_json::from_slice(&data).unwrap(),
        _ => {
            let pdf = root().join(format!(
                "fixtures/wallstreetjournal_{date}_TheWallStreetJournal.pdf"
            ));
            let dll = root().join("crates/importer/pdfium");
            if !pdf.exists() || !dll.join("pdfium.dll").exists() {
                eprintln!("跳过：缺样张或 pdfium.dll");
                return None;
            }
            let out = tmp.join(format!("layout-import/{date}"));
            let importer = duibao_importer::Importer::new(&dll).unwrap();
            let result = importer.import(&pdf, &out, &mut |_| {}).unwrap();
            let info = result.info;
            let json = serde_json::json!({
                "paper": info.paper,
                "date": info.date,
                "weekend": info.weekend,
                "volume": info.volume,
                "number": info.number,
                "pages": result.pages,
            });
            std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
            std::fs::write(&cache, serde_json::to_vec(&json).unwrap()).unwrap();
            json
        }
    };
    let text = |k: &str| json[k].as_str().map(str::to_string);
    Some(Sample {
        meta: IssueMeta {
            paper: text("paper").unwrap(),
            date: text("date").unwrap(),
            weekend: json["weekend"].as_bool().unwrap(),
            volume: text("volume"),
            number: text("number"),
        },
        pages: serde_json::from_value(json["pages"].clone()).unwrap(),
    })
}

fn run(date: &str) {
    let gold_path = root().join(format!("fixtures/golden/{date}.txt"));
    let Ok(gold) = std::fs::read_to_string(&gold_path) else {
        eprintln!("跳过：缺标注 {}", gold_path.display());
        return;
    };
    let Some(sample) = load(date) else { return };
    let layout = analyze(&sample.meta, &sample.pages, &mut FakeCropper);
    let gold = parse_gold(&gold);

    let mut failures = String::new();
    let (mut total, mut complete) = (0, 0);
    for g in gold.iter().filter(|g| !g.optional) {
        total += 1;
        let bad = check(g, &layout.articles);
        if bad.is_empty() {
            complete += 1;
        } else {
            let pages: Vec<&str> = g.pages.iter().map(String::as_str).collect();
            let _ = writeln!(
                failures,
                "  [{}] {}：{}",
                pages.join(" "),
                g.title,
                bad.join("；")
            );
        }
    }
    let titles: BTreeSet<String> = gold.iter().map(|g| norm(&g.title)).collect();
    let extra: Vec<&Article> = layout
        .articles
        .iter()
        .filter(|a| !titles.contains(&norm(&a.title)))
        .collect();
    for a in &extra {
        let title: String = a.title.chars().take(60).collect();
        let _ = writeln!(
            failures,
            "  多出 [{}] {}（{} 词）",
            a.page_label, title, a.word_count
        );
    }
    let photos = layout
        .articles
        .iter()
        .flat_map(|a| &a.figures)
        .filter(|f| f.kind == FigureKind::Photo);
    let (mut all, mut captioned) = (0, 0);
    for f in photos {
        all += 1;
        captioned += usize::from(f.caption.is_some());
    }
    let rate = complete as f32 / total as f32;
    let assigned = layout.stats.assigned_lines as f32 / layout.stats.body_lines.max(1) as f32;
    report(date, &layout, &sample, &failures);
    println!(
        "{failures}{date}：完整 {complete}/{total} = {:.1}%；多出 {} 篇；正文行归属 {:.1}%；\
         照片 {all} 张，带说明 {captioned}",
        rate * 100.0,
        extra.len(),
        assigned * 100.0,
    );
    assert!(rate >= TARGET, "{date} 文章完整率低于 95%");
}

#[test]
fn weekday_issue() {
    run("20261216");
}

#[test]
fn weekend_issue() {
    run("20261212");
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// 左边原版页面叠色框，下面是重排结果。
fn report(date: &str, layout: &Layout, sample: &Sample, failures: &str) {
    let dir = root().join(format!("target/layout-report/{date}"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut html = String::from(
        "<!DOCTYPE html><meta charset=utf-8><title>layout 回归报告</title><style>\
         body{font:14px/1.5 Georgia,serif;margin:20px}.page{position:relative;width:753px;\
         display:inline-block;vertical-align:top;margin:0 12px 12px 0}.page img{width:100%}\
         .box{position:absolute;border:2px solid;font:11px sans-serif}\
         article{max-width:680px;border-top:2px solid #000;margin-top:24px}\
         small{color:#666}pre{background:#fee;padding:8px;white-space:pre-wrap}</style>",
    );
    let _ = write!(html, "<h1>{date}</h1><pre>{}</pre>", escape(failures));
    for page in &sample.pages {
        let regions: Vec<(usize, &Article, Rect)> = layout
            .articles
            .iter()
            .enumerate()
            .flat_map(|(i, a)| {
                a.regions
                    .iter()
                    .filter(|r| r.page_label == page.label)
                    .map(move |r| (i, a, r.rect))
            })
            .collect();
        if regions.is_empty() {
            continue;
        }
        // 页面图只有在本机导入过时才有
        let _ = write!(
            html,
            "<div class=page><b>{0}</b><br><img loading=lazy \
             src=\"../../tmp/layout-import/{date}/{1}\">",
            page.label,
            escape(&page.image_path)
        );
        for (i, a, r) in regions {
            let _ = write!(
                html,
                "<a class=box href=\"#{0}\" title=\"{1}\" style=\"border-color:hsl({2},80%,40%);\
                 left:{3:.1}%;top:calc(21px + {4:.1}px);width:{5:.1}%;height:{6:.1}px\"></a>",
                a.slug,
                escape(&a.title),
                (i * 67) % 360,
                r.x / page.width_pt * 100.0,
                r.y / page.width_pt * 753.0,
                r.width / page.width_pt * 100.0,
                r.height / page.width_pt * 753.0,
            );
        }
        html.push_str("</div>");
    }
    for a in &layout.articles {
        let _ = write!(
            html,
            "<article id=\"{}\"><h2>{}</h2><p><i>{}</i></p><small>{} · {} · {} · 置信度 {:.2} \
             {:?}</small>",
            a.slug,
            escape(&a.title),
            escape(a.subtitle.as_deref().unwrap_or("")),
            a.page_label,
            escape(&a.section),
            escape(&a.authors.join(", ")),
            a.confidence,
            a.warnings,
        );
        for f in &a.figures {
            let _ = write!(
                html,
                "<p><small>[{:?} {}{} {}] {} {}</small></p>",
                f.kind,
                f.source.page_label,
                if f.is_lead { " 主图" } else { "" },
                f.after_paragraph.as_deref().unwrap_or(""),
                escape(f.caption.as_deref().unwrap_or("")),
                escape(f.credit.as_deref().unwrap_or("")),
            );
        }
        for p in &a.paragraphs {
            let tag = if p.kind == ParagraphKind::Subhead {
                "h3"
            } else {
                "p"
            };
            let _ = write!(html, "<{tag}>{}</{tag}>", escape(&p.text));
        }
        html.push_str("</article>");
    }
    std::fs::write(dir.join("index.html"), html).unwrap();
}
