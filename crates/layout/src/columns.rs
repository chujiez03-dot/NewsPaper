//! 一页之内：认标题、分栏成段、把每段正文归到管它的标题下，排出阅读顺序。

use crate::figures::Fig;
use crate::geom::Bx;
use crate::lines::{Line, PageLines};
use crate::roles::{Profile, Role, body_sized, bound, role, stacks};
use crate::text::ends_sentence;
use duibao_contracts::page::PageDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChunkKind {
    Body,
    Subhead,
}

/// 同一栏里连续的几行。
#[derive(Debug, Clone)]
pub(crate) struct Chunk {
    pub label: String,
    pub kind: ChunkKind,
    pub bx: Bx,
    pub lines: Vec<Line>,
    pub drop_cap: Option<String>,
}

/// 一篇文章在一页上的部分。`title` 为空表示没有标题的续文。
#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub page: usize,
    pub label: String,
    pub title: Vec<Line>,
    pub deck: Vec<Line>,
    pub bylines: Vec<Line>,
    pub chunks: Vec<Chunk>,
    pub turn_to: Option<String>,
    pub from: Option<String>,
    pub figures: Vec<Fig>,
}

pub(crate) struct Head {
    /// 标题连同导语的外框
    pub bx: Bx,
    title: Vec<Line>,
    deck: Vec<Line>,
    /// 模块的左右边界
    span: (f32, f32),
}

pub(crate) struct PageLayout {
    pub parts: Vec<Part>,
    /// 和 `parts` 中带标题的部分一一对应的模块信息，给插图归属用
    pub modules: Vec<Module>,
    pub banner: Option<String>,
    pub whats_news: Vec<String>,
    /// 参与分配的正文行数（不含 What's News）
    pub body_lines: usize,
}

pub(crate) struct Module {
    pub part: usize,
    pub head: Bx,
    pub span: (f32, f32),
}

struct Seg {
    chunk: Chunk,
    owner: Option<usize>,
}

/// 项目符号这类图标字形落在私用区。
pub(crate) fn private_use(c: char) -> bool {
    ('\u{e000}'..='\u{f8ff}').contains(&c)
}

/// "+1" 换成下一版的版号（"C1" → "C2"）。
fn resolve(to: &str, label: &str) -> String {
    let digits = label.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    match (to, digits.parse::<u32>()) {
        ("+1", Ok(n)) => format!("{}{}", &label[..label.len() - digits.len()], n + 1),
        _ => to.to_string(),
    }
}

/// 文章内部小标题、清单条目用的字体，不会是一篇的标题。
fn subhead_face(font: &str, size: f32) -> bool {
    font.starts_with("EscrowBanner-")
        || (font.starts_with("EscrowText-") && size < 13.0)
        || font.contains("RetinaNr")
        || (font.starts_with("RetinaBold") && size < 12.3)
}

/// 框的上下左右 14pt 内有图。
fn beside_image(b: &Bx, images: &[Bx]) -> bool {
    images.iter().any(|im| {
        let dx = (im.x0 - b.x1).max(b.x0 - im.x1);
        let dy = (im.y0 - b.y1).max(b.y0 - im.y1);
        dx < 14.0 && dy < 14.0
    })
}

fn bold(font: &str) -> bool {
    font.contains("Bold") && !font.contains("Semibold")
}

/// 把标题级或中号的行叠成块。
fn blocks(lines: &[Line], pick: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &i in pick {
        let l = &lines[i];
        let found = out.iter().position(|b| {
            let last = &lines[*b.last().unwrap()];
            let gap = l.bx.y0 - last.bx.y1;
            (-l.size * 0.5..=l.size * 0.6).contains(&gap)
                && l.bx.x_overlap(&last.bx) > 0.0
                && (l.size - last.size).abs() < 2.0
        });
        match found {
            Some(k) => out[k].push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

fn block_box(lines: &[Line], b: &[usize]) -> Bx {
    bound(b.iter().map(|&i| &lines[i])).unwrap()
}

/// `below` 的上沿离 `bx` 下沿不超过 `max`，且水平有重叠。
fn under(bx: &Bx, below: &Bx, max: f32) -> bool {
    (-4.0..=max).contains(&(below.y0 - bx.y1)) && bx.x_overlap(below) > 8.0
}

pub(crate) fn layout(
    page_index: usize,
    page: &PageDocument,
    pl: &PageLines,
    profile: &Profile,
    images: &[Bx],
) -> PageLayout {
    let lines = &pl.lines;
    let mut roles: Vec<Role> = lines.iter().map(|l| role(l, profile)).collect();
    let label = page.label.clone();
    // 署名折到第二行的部分
    for i in 0..lines.len() {
        if !matches!(roles[i], Role::Body | Role::Other) || lines[i].text.len() >= 30 {
            continue;
        }
        let l = &lines[i];
        let wrapped = (0..i).rev().take(12).any(|j| {
            let above = &lines[j];
            roles[j] == Role::Byline
                && above.font == l.font
                && (-3.0..3.0).contains(&(l.bx.y0 - above.bx.y1))
                && l.bx.x_overlap(&above.bx) > 0.0
        });
        if wrapped {
            roles[i] = Role::Byline;
        }
    }

    let banner = lines
        .iter()
        .zip(&roles)
        .filter(|(l, r)| **r == Role::Banner && l.bx.y0 < 160.0)
        .max_by(|a, b| a.0.size.total_cmp(&b.0.size))
        .map(|(l, _)| l.text.clone());
    let whats_news = whats_news(&label, lines, &mut roles);

    let of = |want: fn(&Role) -> bool| -> Vec<usize> {
        (0..lines.len()).filter(|&i| want(&roles[i])).collect()
    };
    let body = of(|r| *r == Role::Body);
    let body_boxes: Vec<Bx> = body.iter().map(|&i| lines[i].bx).collect();

    // 大标题
    let mut heads: Vec<Head> = Vec::new();
    for b in blocks(lines, &of(|r| *r == Role::Display)) {
        let bx = block_box(lines, &b);
        // 紧挨着图表小字的大字是图题，不是文章标题
        let graphic = lines.iter().zip(&roles).any(|(l, r)| {
            *r == Role::Small && under(&bx, &l.bx, 14.0) && l.bx.x0 < bx.x0 + bx.w() * 0.5
        }) && !body_boxes.iter().any(|x| under(&bx, x, 30.0));
        // 单个词或数字的大字是图表标注
        let words = b
            .iter()
            .flat_map(|&i| lines[i].text.split_whitespace())
            .count();
        // 字库编码坏掉的广告大字
        let chars = b
            .iter()
            .flat_map(|&i| lines[i].text.chars())
            .filter(|c| !c.is_whitespace());
        let (n, alpha) = chars.fold((0, 0), |(n, a), c| {
            (n + 1, a + usize::from(c.is_alphanumeric()))
        });
        let size = lines[b[0]].size;
        let deck_of = heads.iter().position(|h| {
            let big = h.title.iter().map(|l| l.size).fold(0.0, f32::max);
            (size < big * 0.6 && under(&h.bx, &bx, 30.0))
                || (size < big * 0.3 && under(&h.bx, &bx, 90.0))
        });
        // 大标题折下来的单个词
        let tail_of = heads.iter().position(|h| {
            let big = h.title.iter().map(|l| l.size).fold(0.0, f32::max);
            words == 1 && (0.55..1.8).contains(&(size / big)) && under(&h.bx, &bx, 30.0)
        });
        if let Some(k) = tail_of {
            heads[k].title.extend(b.iter().map(|&i| lines[i].clone()));
            heads[k].bx = heads[k].bx.union(&bx);
        } else if let Some(k) = deck_of {
            heads[k].deck.extend(b.iter().map(|&i| lines[i].clone()));
            heads[k].bx = heads[k].bx.union(&bx);
        } else if !graphic && words > 1 && alpha * 5 >= n * 3 {
            heads.push(Head {
                bx,
                title: b.iter().map(|&i| lines[i].clone()).collect(),
                deck: Vec::new(),
                span: (0.0, page.width_pt),
            });
        }
    }

    // 中号字：导语 / 短讯标题 / 小标题 / 引语（丢掉）
    let mut subheads: Vec<Vec<usize>> = Vec::new();
    let mut quotes: Vec<Bx> = Vec::new();
    // 粗体、但按严格条件够不上标题的
    let mut unsure: Vec<Vec<usize>> = Vec::new();
    for b in blocks(lines, &of(|r| *r == Role::Mid)) {
        let bx = block_box(lines, &b);
        let first = &lines[b[0]];
        let words: Vec<&str> = b
            .iter()
            .flat_map(|&i| lines[i].text.split_whitespace())
            .collect();
        // 三个词以内的多半是人名、产品名之类的小标题
        let name_like = words.len() <= 3;
        let body_below = body_boxes.iter().any(|x| under(&bx, x, 14.0));
        let deck_of = heads
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                let big = h.title[0].size;
                big >= 15.5 && big > first.size + 2.0 && under(&h.bx, &bx, 30.0)
            })
            .map(|(k, h)| (k, bx.y0 - h.bx.y1))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0);
        if let Some(k) = deck_of {
            heads[k].deck.extend(b.iter().map(|&i| lines[i].clone()));
            heads[k].bx = heads[k].bx.union(&bx);
        } else if bold(&first.font)
            && !subhead_face(&first.font, first.size)
            && !name_like
            && b.iter()
                .any(|&i| lines[i].text.chars().any(char::is_lowercase))
            && (b.len() >= 2 || words.len() >= 4)
            && lines.iter().zip(&roles).any(|(l, r)| {
                matches!(r, Role::Body | Role::Other | Role::Byline) && under(&bx, &l.bx, 40.0)
            })
        {
            heads.push(Head {
                bx,
                title: b.iter().map(|&i| lines[i].clone()).collect(),
                deck: Vec::new(),
                span: (0.0, page.width_pt),
            });
        } else if body_below
            && b.len() <= 2
            && (name_like || bold(&first.font))
            && b.iter()
                .any(|&i| lines[i].text.chars().any(char::is_lowercase))
        {
            subheads.push(b);
        } else {
            quotes.push(bx);
            if bold(&first.font) {
                unsure.push(b);
            }
        }
    }
    // 和本版短讯标题同一字体字号的短标题（如 "Sample Column"）也算标题
    let styles: Vec<(String, f32)> = heads
        .iter()
        .filter(|h| h.title[0].size < 15.5)
        .map(|h| (h.title[0].font.clone(), h.title[0].size))
        .collect();
    let same_style = |b: &[usize]| {
        let first = &lines[b[0]];
        first.text.chars().any(char::is_lowercase)
            && styles
                .iter()
                .any(|(f, s)| *f == first.font && (s - first.size).abs() < 0.2)
    };
    for b in subheads.iter().chain(&unsure).filter(|b| same_style(b)) {
        heads.push(Head {
            bx: block_box(lines, b),
            title: b.iter().map(|&i| lines[i].clone()).collect(),
            deck: Vec::new(),
            span: (0.0, page.width_pt),
        });
    }
    subheads.retain(|b| !same_style(b));

    // 正文分栏成段。夹在正文里的整行粗体、斜体（字体族不同）一并收进来
    let mut used = vec![false; lines.len()];
    let loose: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let l = &lines[i];
            // 段首的粗体起首语是排满整栏的；上面没有正文、又排不满的是栏目署名
            let kicker = bold(&l.font)
                && !l.text.starts_with(private_use)
                // "FOR MOST of…" 这种小型大写起首是文章开头
                && l.text.split_whitespace().take(2).any(|w| w.chars().any(char::is_lowercase))
                && l.text.chars().any(char::is_lowercase)
                && !body_boxes.iter().any(|b| {
                    let above = (-3.0..3.0).contains(&(l.bx.y0 - b.y1));
                    let full = (-3.0..3.0).contains(&(b.y0 - l.bx.y1)) && l.bx.x1 > b.x1 - 4.0;
                    (above || full) && l.bx.x_overlap(b) > 0.0
                });
            roles[i] == Role::Other
                && !kicker
                && body_sized(l.size, profile.body_size)
                && body_boxes.iter().any(|b| {
                    let gap = (l.bx.y0 - b.y1).max(b.y0 - l.bx.y1);
                    gap < 3.0 && l.bx.x_overlap_ratio(b) > 0.9
                })
                && (bold(&l.font)
                    || !images
                        .iter()
                        .any(|im| im.x_overlap(&l.bx) > 0.0 && (l.bx.y0 - im.y1).abs() < 16.0))
        })
        .collect();
    let mut segs: Vec<Seg> = Vec::new();
    // 不算正文、但仍占着版面的块
    let mut set_aside: Vec<Bx> = Vec::new();
    let text_pick: Vec<usize> = body.iter().chain(&loose).copied().collect();
    for s in stacks(lines, &text_pick, false) {
        let letters = |&i: &usize| lines[i].text.chars().any(char::is_alphabetic);
        let clue = |&i: &usize| lines[i].text.starts_with(|c: char| c.is_ascii_digit());
        // 紧贴图片的几行无衬线字是图片说明
        let sans = s.iter().all(|&i| lines[i].font.starts_with("Retina"));
        // 居中排的几行也是说明或清单
        let centred = s.len() >= 2 && {
            let first = lines[s[0]].bx;
            s.iter()
                .all(|&i| (lines[i].bx.cx() - first.cx()).abs() < 1.5)
                && s.iter().any(|&i| (lines[i].bx.x0 - first.x0).abs() > 4.0)
        };
        if sans && (centred || (s.len() <= 9 && beside_image(&block_box(lines, &s), images))) {
            set_aside.push(block_box(lines, &s));
            continue;
        }
        let book = |i: &usize| lines[*i].text.contains(" pages, $");
        if s.len() <= 8 && s.iter().any(book) {
            continue;
        }
        // 比分表、填字游戏提示
        if !s.iter().any(letters)
            || (s.len() >= 4 && s.iter().filter(|i| clue(i)).count() * 5 > s.len() * 2)
        {
            continue;
        }
        let chunk: Vec<Line> = s.iter().map(|&i| lines[i].clone()).collect();
        s.iter().for_each(|&i| used[i] = true);
        segs.push(Seg {
            chunk: Chunk {
                label: label.clone(),
                kind: ChunkKind::Body,
                bx: bound(&chunk).unwrap(),
                lines: chunk,
                drop_cap: None,
            },
            owner: None,
        });
    }
    let body_lines = text_pick.len();
    for b in subheads {
        let chunk: Vec<Line> = b.iter().map(|&i| lines[i].clone()).collect();
        // 侧栏清单的标题跟着清单一起丢掉
        let bx = bound(&chunk).unwrap();
        if set_aside.iter().any(|o| under(&bx, o, 16.0)) {
            continue;
        }
        segs.push(Seg {
            chunk: Chunk {
                label: label.clone(),
                kind: ChunkKind::Subhead,
                bx: bound(&chunk).unwrap(),
                lines: chunk,
                drop_cap: None,
            },
            owner: None,
        });
    }
    // 首字下沉挂到紧挨着它右边的段上
    for i in 0..lines.len() {
        if roles[i] != Role::DropCap {
            continue;
        }
        let cap = lines[i].bx;
        let target = segs
            .iter_mut()
            .filter(|s| {
                s.chunk.kind == ChunkKind::Body
                    && s.chunk.bx.y_overlap(&cap) > 4.0
                    && s.chunk.bx.x0 - cap.x0 < 20.0
                    && s.chunk.bx.x1 > cap.x1
                    && cap.x0 - s.chunk.bx.x0 > -20.0
            })
            .min_by(|a, b| a.chunk.bx.y0.total_cmp(&b.chunk.bx.y0));
        if let Some(s) = target {
            s.chunk.drop_cap = Some(lines[i].text.trim().to_string());
        }
    }

    // 模块左右边界：向两侧扩到被别的模块挡住为止
    let head_boxes: Vec<Bx> = heads.iter().map(|h| h.bx).collect();
    for (k, h) in heads.iter_mut().enumerate() {
        let (mut left, mut right) = (0.0f32, page.width_pt);
        let top = h.bx.y0;
        let mut limit = |o: &Bx| {
            if o.x0 >= h.bx.x1 - 3.0 {
                right = right.min(o.x0 - 1.0);
            } else if o.x1 <= h.bx.x0 + 3.0 {
                left = left.max(o.x1 + 1.0);
            }
        };
        for o in segs.iter().map(|s| &s.chunk.bx).chain(&set_aside) {
            if o.y0 < top - 30.0 && o.y1 > top + 6.0 {
                limit(o);
            }
        }
        for o in images {
            if o.y0 < top - 25.0 && o.y1 > top + 25.0 {
                limit(o);
            }
        }
        for (j, o) in head_boxes.iter().enumerate() {
            if j != k && (o.y0 - top).abs() < 60.0 {
                limit(o);
            }
        }
        h.span = (left, right);
    }

    // 归属：覆盖本段中线的标题里位置最靠下的那个
    for s in &mut segs {
        let b = s.chunk.bx;
        let found: Vec<(usize, &Head)> = heads
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                let own = b.x_overlap(&h.bx) > 0.0;
                let in_span = b.cx() >= h.span.0 - 4.0 && b.cx() <= h.span.1 + 4.0;
                (own || in_span) && h.bx.y0 <= b.y0 + 30.0 && b.y1 > h.bx.y1 - 2.0
            })
            .collect();
        let low = found.iter().map(|f| f.1.bx.y0).fold(f32::MIN, f32::max);
        // 上沿差不多齐的几个标题里：正上方的优先，其次是左边最近的（文字向右排）
        let rank = |h: &Head| {
            if b.x_overlap(&h.bx) > 0.0 {
                (2, b.x_overlap(&h.bx))
            } else if h.bx.x0 < b.x0 {
                (1, h.bx.x0)
            } else {
                (0, -h.bx.x0)
            }
        };
        s.owner = found
            .iter()
            .filter(|f| f.1.bx.y0 > low - 14.0)
            .max_by(|a, b| {
                let (a, b) = (rank(a.1), rank(b.1));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .map(|f| f.0);
    }

    module_breaks(&mut segs, &heads, lines, &roles, images, &quotes);
    flanks(&mut segs, &heads);
    rows(&mut segs);

    // 署名和跳转行
    let mut parts: Vec<Part> = heads
        .iter()
        .map(|h| Part {
            page: page_index,
            label: label.clone(),
            title: h.title.clone(),
            deck: h.deck.clone(),
            bylines: Vec::new(),
            chunks: Vec::new(),
            turn_to: None,
            from: None,
            figures: Vec::new(),
        })
        .collect();
    let orphan = parts.len();
    parts.push(Part {
        page: page_index,
        label: label.clone(),
        title: Vec::new(),
        deck: Vec::new(),
        bylines: Vec::new(),
        chunks: Vec::new(),
        turn_to: None,
        from: None,
        figures: Vec::new(),
    });

    for i in 0..lines.len() {
        let l = &lines[i];
        match &roles[i] {
            Role::TurnTo(to) => {
                let k = segs
                    .iter()
                    .filter(|s| s.chunk.bx.x_overlap(&l.bx) > 0.0 && s.chunk.bx.y0 < l.bx.y0)
                    .max_by(|a, b| a.chunk.bx.y1.total_cmp(&b.chunk.bx.y1))
                    .map(|s| s.owner.unwrap_or(orphan));
                if let Some(k) = k {
                    parts[k].turn_to = Some(resolve(to, &page.label));
                }
            }
            Role::From(from) => {
                let k = segs
                    .iter()
                    .filter(|s| {
                        s.chunk.bx.x_overlap(&l.bx) > 0.0 && under(&l.bx, &s.chunk.bx, 40.0)
                    })
                    .min_by(|a, b| a.chunk.bx.y0.total_cmp(&b.chunk.bx.y0))
                    .map(|s| s.owner.unwrap_or(orphan));
                if let Some(k) = k {
                    parts[k].from = Some(from.clone());
                }
            }
            Role::Byline => {
                let k = segs
                    .iter()
                    .filter(|s| {
                        s.owner.is_some()
                            && s.chunk.bx.x_overlap(&l.bx) > 0.0
                            && (s.chunk.bx.y0 - l.bx.y1).max(l.bx.y0 - s.chunk.bx.y1) < 40.0
                    })
                    .min_by(|a, b| {
                        let d = |s: &Seg| (s.chunk.bx.y0 - l.bx.y1).abs();
                        d(a).total_cmp(&d(b))
                    })
                    .and_then(|s| s.owner)
                    .or_else(|| heads.iter().position(|h| under(&h.bx, &l.bx, 30.0)));
                if let Some(k) = k {
                    parts[k].bylines.push(l.clone());
                }
            }
            _ => {}
        }
    }

    for s in segs {
        parts[s.owner.unwrap_or(orphan)].chunks.push(s.chunk);
    }
    for p in &mut parts {
        order(&mut p.chunks);
    }
    rejoin(&mut parts, &heads);
    let modules = heads
        .iter()
        .enumerate()
        .map(|(k, h)| Module {
            part: k,
            head: h.bx,
            span: h.span,
        })
        .collect();

    PageLayout {
        parts,
        modules,
        banner,
        whats_news,
        body_lines,
    }
}

/// 栏里出现大段空白又接着正文，说明下面是另一个模块（多半是没有标题的续文）。
fn module_breaks(
    segs: &mut [Seg],
    heads: &[Head],
    lines: &[Line],
    roles: &[Role],
    images: &[Bx],
    quotes: &[Bx],
) {
    let filler: Vec<Bx> = lines
        .iter()
        .zip(roles)
        .filter(|(l, r)| match r {
            Role::Junk => false,
            Role::Body => l.font.starts_with("Retina"),
            _ => true,
        })
        .map(|(l, _)| l.bx)
        .chain(images.iter().copied())
        .chain(quotes.iter().copied())
        .collect();
    let mut broken: Vec<(usize, f32)> = Vec::new();
    for s in segs.iter() {
        let Some(owner) = s.owner else { continue };
        let b = s.chunk.bx;
        let top = heads[owner].bx.y0;
        let overlaps = |o: &Bx| o.x_overlap(&b) > b.w().min(o.w()) * 0.3;
        let above_text = segs
            .iter()
            .filter(|o| o.owner == Some(owner))
            .map(|o| o.chunk.bx)
            .filter(|o| overlaps(o) && o.y1 <= b.y0 + 3.0)
            .map(|o| o.y1)
            .fold(f32::MIN, f32::max);
        if above_text == f32::MIN || above_text < top {
            continue;
        }
        // 中间的图、引语、小标题都算占位，看剩下最大的一段空白
        let mut fill: Vec<&Bx> = filler
            .iter()
            .filter(|o| overlaps(o) && o.y0 < b.y0 && o.y1 > above_text)
            .collect();
        fill.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        let (mut floor, mut gap) = (above_text, 0.0f32);
        for o in fill {
            gap = gap.max(o.y0 - floor);
            floor = floor.max(o.y1);
        }
        if gap.max(b.y0 - floor) > 30.0 {
            broken.push((owner, b.y0));
        }
    }
    // 从上往下传：和断开处顶端对齐的几栏、以及接在它们下面的，都不归这个标题
    let mut order: Vec<usize> = (0..segs.len()).collect();
    order.sort_by(|&a, &b| segs[a].chunk.bx.y0.total_cmp(&segs[b].chunk.bx.y0));
    let mut gone = vec![false; segs.len()];
    for &i in &order {
        let Some(owner) = segs[i].owner else { continue };
        let b = segs[i].chunk.bx;
        let aligned = broken
            .iter()
            .any(|&(o, top)| o == owner && (b.y0 - top).abs() < 12.0);
        let above = order
            .iter()
            .filter(|&&j| j != i && segs[j].owner == Some(owner))
            .filter(|&&j| {
                let o = segs[j].chunk.bx;
                o.y1 <= b.y0 + 3.0 && o.x_overlap(&b) > b.w().min(o.w()) * 0.3
            })
            .max_by(|&&x, &&y| segs[x].chunk.bx.y1.total_cmp(&segs[y].chunk.bx.y1));
        gone[i] = aligned || above.is_some_and(|&j| gone[j]);
    }
    for (s, gone) in segs.iter_mut().zip(gone) {
        if gone {
            s.owner = None;
        }
    }
}

/// 大标题居中时，正文从两侧的栏往下绕：标题宽度之外、纵向跨过标题的栏归它，
/// 这一栏其余没主的段落也跟着走。
fn flanks(segs: &mut [Seg], heads: &[Head]) {
    for (k, h) in heads.iter().enumerate() {
        if h.title[0].size < 15.5 {
            continue;
        }
        let outside = |b: &Bx| b.x_overlap(&h.bx) <= 0.0;
        let columns: Vec<Bx> = segs
            .iter()
            .filter(|s| s.owner.is_none() || s.owner == Some(k))
            .map(|s| s.chunk.bx)
            .filter(|b| outside(b) && b.y1 > h.bx.y1)
            .collect();
        for s in segs.iter_mut() {
            let b = s.chunk.bx;
            // 这一栏在下面有它的段落，或这一栏本身纵向跨过标题
            let mine = columns.iter().any(|c| {
                c.x_overlap_ratio(&b) > 0.5 && c.y1 >= b.y0 && (c.y0 < h.bx.y0 || b.y0 < h.bx.y0)
            });
            if s.owner.is_none() && outside(&b) && b.y0 < h.bx.y0 && mine {
                s.owner = Some(k);
            }
        }
    }
}

/// 和某篇文章三栏以上顶端齐平、紧挨在右边的一栏，也是它的。
fn rows(segs: &mut [Seg]) {
    for i in 0..segs.len() {
        if segs[i].owner.is_some() {
            continue;
        }
        let b = segs[i].chunk.bx;
        let level: Vec<(usize, f32)> = segs
            .iter()
            .filter(|t| (t.chunk.bx.y0 - b.y0).abs() < 4.0 && t.chunk.bx.x1 < b.x0)
            .filter_map(|t| t.owner.map(|k| (k, t.chunk.bx.x1)))
            .collect();
        let near = level.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some(&(k, x1)) = near
            && b.x0 - x1 < b.w() * 1.5
            && level.iter().filter(|l| l.0 == k).count() >= 3
        {
            segs[i].owner = Some(k);
        }
    }
}

/// 文章不会从句子中间开头：小写起首的首段如果不在自己标题下面，
/// 就接回左边那篇断在句中的文章。
fn rejoin(parts: &mut [Part], heads: &[Head]) {
    for k in 0..parts.len() {
        while let Some(c) = parts[k].chunks.first() {
            let lower = c.drop_cap.is_none()
                && c.kind == ChunkKind::Body
                && c.lines[0].text.starts_with(char::is_lowercase);
            let under_head = heads.get(k).is_some_and(|h| h.bx.x_overlap(&c.bx) > 0.0);
            if !lower || under_head || parts[k].from.is_some() {
                break;
            }
            let (x, top) = (c.bx.x0, c.bx.y0);
            let target = (0..parts.len())
                .filter(|&j| j != k)
                .flat_map(|j| parts[j].chunks.iter().map(move |c| (j, c)))
                .filter(|(_, c)| {
                    let text = c.lines.last().map_or("", |l| l.text.as_str());
                    c.kind == ChunkKind::Body && !ends_sentence(text) && c.bx.x1 <= x + 3.0
                })
                .map(|(j, c)| (j, (c.bx.y0 - top).abs() < 14.0, c.bx.x1))
                .max_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)));
            let Some((j, _, _)) = target else { break };
            let chunk = parts[k].chunks.remove(0);
            parts[j].chunks.push(chunk);
            order(&mut parts[j].chunks);
        }
    }
}

/// 阅读顺序：先按栏从左到右，栏内从上到下。
pub(crate) fn order(chunks: &mut Vec<Chunk>) {
    let mut by_x: Vec<Chunk> = std::mem::take(chunks);
    by_x.sort_by(|a, b| {
        a.bx.x0
            .total_cmp(&b.bx.x0)
            .then(a.bx.y0.total_cmp(&b.bx.y0))
    });
    let mut columns: Vec<(Bx, Vec<Chunk>)> = Vec::new();
    for c in by_x {
        match columns
            .iter_mut()
            .find(|(col, _)| col.x_overlap(&c.bx) > col.w().min(c.bx.w()) * 0.5)
        {
            Some((_, list)) => list.push(c),
            None => columns.push((c.bx, vec![c])),
        }
    }
    columns.sort_by(|a, b| a.0.x0.total_cmp(&b.0.x0));
    for (_, mut list) in columns {
        list.sort_by(|a, b| a.bx.y0.total_cmp(&b.bx.y0));
        chunks.append(&mut list);
    }
}

/// 头版左栏的 What's News：按 "◆" 分条，从版面里摘出去。
fn whats_news(label: &str, lines: &[Line], roles: &mut [Role]) -> Vec<String> {
    if label != "A1" {
        return Vec::new();
    }
    let Some(head) = lines
        .iter()
        .find(|l| l.size >= 18.0 && l.text.to_ascii_lowercase().starts_with("what"))
    else {
        return Vec::new();
    };
    let (left, top) = (head.bx.x0 - 20.0, head.bx.y0);
    let right = left + 140.0;
    let mut items: Vec<Vec<&Line>> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.bx.y0 < top || l.bx.x0 < left || l.bx.x1 > right {
            continue;
        }
        let text_size = (7.5..10.0).contains(&l.size);
        if text_size && l.text.starts_with('◆') {
            items.push(vec![l]);
        } else if text_size
            && !matches!(roles[i], Role::TurnTo(_))
            && let Some(item) = items.last_mut()
        {
            let prev = item.last().unwrap();
            if l.bx.y0 - prev.bx.y1 < 4.0 {
                item.push(l);
            }
        }
        roles[i] = Role::Junk;
    }
    items
        .iter()
        .map(|item| {
            let mut text = String::new();
            for l in item {
                if text.ends_with('-') {
                    text.pop();
                } else if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(l.text.trim_start_matches('◆').trim());
            }
            text
        })
        .filter(|t| !t.is_empty())
        .collect()
}
