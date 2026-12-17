//! duibao-layout：页面对象 → 文章对象和本期清单。职责见本目录 README.md。
//!
//! 只针对《华尔街日报》印刷版。不读 PDF、不写文件；裁图交给调用方实现的 [`Cropper`]。

mod article;
mod columns;
mod figures;
mod geom;
mod jump;
mod lines;
mod puzzle;
mod roles;
mod score;
mod sections;
mod text;

use duibao_contracts::SCHEMA_VERSION;
use duibao_contracts::article::{Article, Figure, FigureKind, ParagraphKind};
use duibao_contracts::common::{Rect, SourceRegion};
use duibao_contracts::issue::{IssueManifest, PageSummary, Section};
use duibao_contracts::page::{PageDocument, PageKind, TextSource};
use geom::Bx;
use std::collections::{HashMap, HashSet};

/// 一期的基本信息，调用方从 importer 的结果里填。
#[derive(Debug, Clone)]
pub struct IssueMeta {
    pub paper: String,
    pub date: String,
    pub weekend: bool,
    pub volume: Option<String>,
    pub number: Option<String>,
}

/// 裁好并存盘的插图。
#[derive(Debug, Clone)]
pub struct Crop {
    /// 相对本期文件夹
    pub path: String,
    pub width_px: u32,
    pub height_px: u32,
}

/// 由调用方提供：把 `page` 上的 `rect` 渲染成图片存盘。`name` 不含扩展名，期内唯一。
pub trait Cropper {
    fn crop(&mut self, page: &PageDocument, rect: Rect, name: &str) -> Result<Crop, String>;
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub manifest: IssueManifest,
    pub articles: Vec<Article>,
    pub stats: Stats,
}

/// 正文行的去向，用来发现整块漏掉的内容。
#[derive(Debug, Clone, Copy, Default)]
pub struct Stats {
    pub body_lines: usize,
    pub assigned_lines: usize,
}

/// 正文太短的"文章"多半是预告、图题一类。
const MIN_CHARS: usize = 80;

pub fn analyze(meta: &IssueMeta, pages: &[PageDocument], cropper: &mut dyn Cropper) -> Layout {
    let mut ordered: Vec<&PageDocument> = pages.iter().collect();
    ordered.sort_by_key(|p| (p.pdf_page_index, p.spread_half.map(|h| h as u8)));
    let news: Vec<&PageDocument> = ordered
        .iter()
        .copied()
        .filter(|p| p.kind == PageKind::News)
        .collect();
    let mut page_lines: Vec<lines::PageLines> = news.iter().map(|p| lines::build(p)).collect();
    // 填字模块先整块切掉
    let puzzles: Vec<Option<Bx>> = news
        .iter()
        .zip(&mut page_lines)
        .map(|(p, pl)| puzzle::cut(pl, p.height_pt, p.width_pt))
        .collect();
    let profile = roles::profile(&page_lines);
    let dict = text::Dict::new(
        page_lines
            .iter()
            .flat_map(|p| &p.lines)
            .map(|l| l.text.as_str()),
    );
    let editorial = editorial_families(&page_lines);

    let mut stats = Stats::default();
    let mut whats_news = Vec::new();
    let mut banners: HashMap<usize, String> = HashMap::new();
    let mut parts = Vec::new();
    for (i, (page, pl)) in news.iter().zip(&mut page_lines).enumerate() {
        let images = figures::merge(
            page.images
                .iter()
                .map(|r| Bx::from_rect(&r.rect))
                .filter(|b| puzzles[i].is_none_or(|p| !(p.x0..=p.x1).contains(&b.cx()) || b.cy() < p.y0))
                .collect(),
        );
        let mut layout = columns::layout(i, page, pl, &profile, &images);
        stats.body_lines += layout.body_lines;
        whats_news.append(&mut layout.whats_news);
        if let Some(banner) = layout.banner.take() {
            banners.insert(i, sections::canonical(&title_case(&banner)));
        }
        for (part, figure) in figures::find(&layout, pl, &images, &editorial, &profile, &dict) {
            layout.parts[part].figures.push(figure);
        }
        for part in layout.parts {
            let chars: usize = part
                .chunks
                .iter()
                .flat_map(|c| &c.lines)
                .map(|l| l.text.len())
                .sum();
            // 无标题的续文不管长短都留给拼接
            if chars >= MIN_CHARS || (part.title.is_empty() && chars > 0) {
                parts.push(part);
            }
        }
    }
    let stories = jump::stitch(parts);
    stats.assigned_lines = stories
        .iter()
        .flat_map(|s| &s.parts)
        .flat_map(|p| &p.chunks)
        .filter(|c| c.kind == columns::ChunkKind::Body)
        .map(|c| c.lines.len())
        .sum();

    let mut slugs: HashSet<String> = HashSet::new();
    let mut articles = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    for story in stories {
        let first = &story.parts[0];
        let paragraphs = article::paragraphs(&story.parts, &dict);
        if paragraphs.is_empty() {
            continue;
        }
        let mut title = join_lines(&first.title, &dict);
        if title.is_empty() {
            // 接不上原文的续版：保留续版自己的内容
            title = paragraphs[0].text.chars().take(40).collect();
        }
        let base = text::slug(&first.label, &title);
        let mut slug = base.clone();
        let mut n = 2;
        while !slugs.insert(slug.clone()) {
            slug = format!("{base}-{n}");
            n += 1;
        }
        let subtitle = Some(join_lines(&first.deck, &dict)).filter(|s| !s.is_empty());
        let authors = text::authors(&join_lines(&first.bylines, &dict));
        let section = banners.get(&first.page).cloned().unwrap_or_else(|| {
            if first.label == "A1" {
                "Page One".into()
            } else {
                String::new()
            }
        });

        // 填字游戏的提示语不是文章：题号占比高，而且同版确实印着填字的 Across / Down
        if is_clue_list(&paragraphs) && story.parts.iter().any(|p| has_puzzle(news[p.page])) {
            continue;
        }
        let mut figures_out: Vec<Figure> = Vec::new();
        let mut warnings = story.warnings.clone();
        let mut wanted: Vec<(&columns::Part, &figures::Fig)> = story
            .parts
            .iter()
            .flat_map(|p| p.figures.iter().map(move |f| (p, f)))
            .collect();
        wanted.sort_by(|a, b| b.1.bx.area().total_cmp(&a.1.bx.area()));
        let lead = wanted.iter().position(|w| w.1.kind == FigureKind::Photo);
        for (n, &(part, f)) in wanted.iter().enumerate() {
            let rect = f.bx.rect();
            let name = format!("{slug}-f{}", n + 1);
            let crop = match cropper.crop(news[part.page], rect, &name) {
                Ok(crop) => crop,
                Err(_) => {
                    warnings.push("figure_crop_failed".into());
                    continue;
                }
            };
            let is_lead = lead == Some(n);
            let after_paragraph = paragraphs
                .iter()
                .rev()
                .filter(|_| !is_lead)
                .find(|p| {
                    p.kind != ParagraphKind::Subhead
                        && p.regions.iter().any(|r| {
                            let b = Bx::from_rect(&r.rect);
                            r.page_label == part.label
                                && b.x_overlap(&f.bx) > 0.0
                                && b.y1 <= f.bx.y0 + 5.0
                        })
                })
                .map(|p| p.id.clone());
            figures_out.push(Figure {
                id: format!("f{}", figures_out.len() + 1),
                kind: f.kind,
                is_lead,
                after_paragraph,
                path: crop.path,
                width_px: crop.width_px,
                height_px: crop.height_px,
                caption: f.caption.clone(),
                credit: f.credit.clone(),
                source: SourceRegion {
                    page_label: part.label.clone(),
                    rect,
                },
            });
        }

        let regions = regions(&story.parts);
        let word_count = paragraphs
            .iter()
            .map(|p| p.text.split_whitespace().count() as u32)
            .sum();
        let ocr = story
            .parts
            .iter()
            .any(|p| news[p.page].text_source != TextSource::TextLayer);
        let confidence = score::confidence(&paragraphs, word_count, ocr, &mut warnings);

        match sections.iter_mut().find(|s| s.name == section) {
            Some(s) => s.article_slugs.push(slug.clone()),
            None => sections.push(Section {
                name: section.clone(),
                article_slugs: vec![slug.clone()],
            }),
        }
        articles.push(Article {
            schema_version: SCHEMA_VERSION,
            slug,
            issue_date: meta.date.clone(),
            page_label: first.label.clone(),
            section,
            title,
            subtitle,
            authors,
            regions,
            paragraphs,
            figures: figures_out,
            word_count,
            confidence,
            warnings,
        });
    }

    let manifest = IssueManifest {
        schema_version: SCHEMA_VERSION,
        paper: meta.paper.clone(),
        date: meta.date.clone(),
        weekend: meta.weekend,
        volume: meta.volume.clone(),
        number: meta.number.clone(),
        sections,
        whats_news,
        pages: ordered
            .iter()
            .map(|p| PageSummary {
                label: p.label.clone(),
                kind: p.kind,
                thumbnail_path: p.thumbnail_path.clone(),
                image_path: p.image_path.clone(),
            })
            .collect(),
    };
    Layout {
        manifest,
        articles,
        stats,
    }
}

/// 版面上单独成行的 Across 和 Down 是填字游戏的提示语标题。
fn has_puzzle(page: &PageDocument) -> bool {
    let has = |word: &str| {
        page.blocks.iter().flat_map(|b| &b.lines).any(|l| {
            let t: String = l.spans.iter().map(|s| s.text.as_str()).collect();
            t.trim() == word
        })
    };
    has("Across") && has("Down")
}

/// 填字提示语：大量单独的 1–2 位题号夹在短句之间（实测 18%–23%，文章最高约 6%）。
fn is_clue_list(paragraphs: &[duibao_contracts::article::Paragraph]) -> bool {
    let words = paragraphs.iter().flat_map(|p| p.text.split_whitespace());
    let (mut all, mut numbers) = (0usize, 0usize);
    for w in words {
        all += 1;
        numbers += usize::from(w.len() <= 2 && w.bytes().all(|b| b.is_ascii_digit()));
    }
    numbers >= 10 && numbers * 100 > all * 12
}

/// 出现在 3 个以上版面的字体族。
fn editorial_families(pages: &[lines::PageLines]) -> HashSet<String> {
    let mut seen: HashMap<&str, HashSet<usize>> = HashMap::new();
    for (i, p) in pages.iter().enumerate() {
        for l in p.lines.iter().chain(&p.vertical) {
            seen.entry(l.family()).or_default().insert(i);
        }
    }
    let need = pages.len().min(3);
    seen.into_iter()
        .filter(|(_, pages)| pages.len() >= need)
        .map(|(f, _)| f.to_string())
        .collect()
}

fn join_lines(lines: &[lines::Line], dict: &text::Dict) -> String {
    let mut out = String::new();
    lines.iter().for_each(|l| dict.append(&mut out, &l.text));
    out
}

/// 每页每栏一块。
fn regions(parts: &[columns::Part]) -> Vec<SourceRegion> {
    let mut out: Vec<SourceRegion> = Vec::new();
    for p in parts {
        let heading = roles::bound(p.title.iter().chain(&p.deck));
        let boxes = heading.into_iter().chain(p.chunks.iter().map(|c| c.bx));
        out.extend(boxes.map(|b| SourceRegion {
            page_label: p.label.clone(),
            rect: b.rect(),
        }));
    }
    out
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            if w.contains('.') {
                return w.to_string();
            }
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_string() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
