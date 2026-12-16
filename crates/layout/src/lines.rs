//! 从 span 重新拼行。M1 的 block/line 按内容流聚合，两端对齐的行常被切成几段，
//! 这里按基线和栏间空白重拼。

use crate::geom::Bx;
use duibao_contracts::page::PageDocument;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub bx: Bx,
    pub text: String,
    /// 行内字数最多的字体和字号
    pub font: String,
    pub size: f32,
}

impl Line {
    /// 字体族：字体名第一个 '-' 之前的部分。
    pub fn family(&self) -> &str {
        family(&self.font)
    }
}

pub(crate) fn family(font: &str) -> &str {
    font.split('-').next().unwrap_or(font)
}

/// 字体族去掉粗细后缀："ExchangeBold"、"ExchangeBook" 是一家。
fn stem(font: &str) -> &str {
    let f = family(font);
    ["Semibold", "Bold", "Book", "Medium", "Light", "Roman"]
        .iter()
        .find_map(|w| f.strip_suffix(w))
        .unwrap_or(f)
}

pub(crate) struct PageLines {
    /// 水平文字，按从上到下、从左到右
    pub lines: Vec<Line>,
    /// 竖排文字（照片署名）
    pub vertical: Vec<Line>,
}

struct Span<'a> {
    bx: Bx,
    text: &'a str,
    font: &'a str,
    size: f32,
}

pub(crate) fn build(page: &PageDocument) -> PageLines {
    let mut spans: Vec<Span> = Vec::new();
    let mut vertical = Vec::new();
    for block in &page.blocks {
        for line in &block.lines {
            for s in &line.spans {
                if s.text.trim().is_empty() {
                    continue;
                }
                let bx = Bx::from_rect(&s.rect);
                let rot = s.rotation_deg.rem_euclid(360.0);
                if (rot - 270.0).abs() < 2.0 || (rot - 90.0).abs() < 2.0 {
                    vertical.push(Line {
                        bx,
                        text: s.text.trim().to_string(),
                        font: s.font.clone(),
                        size: s.size_pt,
                    });
                    continue;
                }
                // 斜向水印
                if rot > 2.0 && rot < 358.0 {
                    continue;
                }
                // 页顶的使用限制声明
                if bx.y1 < 16.0 {
                    continue;
                }
                spans.push(Span {
                    bx,
                    text: &s.text,
                    font: &s.font,
                    size: s.size_pt,
                });
            }
        }
    }

    // 从左到右续接：和左边基线相近（2.2pt 内）的最近一段比
    spans.sort_by(|a, b| {
        a.bx.x0
            .total_cmp(&b.bx.x0)
            .then(a.bx.y1.total_cmp(&b.bx.y1))
    });
    let index = SpanIndex::new(&spans);
    let mut open: Vec<Vec<usize>> = Vec::new();
    // 各组按末段基线分桶，免得逐个比
    let mut rows: HashMap<i32, Vec<usize>> = HashMap::new();
    let row_of = |y: f32| (y / 10.0).floor() as i32;
    for (i, s) in spans.iter().enumerate() {
        let row = row_of(s.bx.y1);
        // 只和左边最近的一段比：隔着别的段接上去就串栏了。
        // 字号悬殊的（首字下沉、相邻大标题）分别续接
        let target = (row - 1..=row + 1)
            .filter_map(|r| rows.get(&r))
            .flatten()
            .map(|&k| (k, &spans[*open[k].last().unwrap()]))
            .filter(|(_, prev)| {
                (prev.bx.y1 - s.bx.y1).abs() <= 2.2 && (0.65..=1.55).contains(&(s.size / prev.size))
            })
            .max_by(|a, b| a.1.bx.x1.total_cmp(&b.1.bx.x1))
            .filter(|(_, prev)| index.same_line(prev, s))
            .map(|(k, _)| k);
        let k = match target {
            Some(k) => {
                let old = row_of(spans[*open[k].last().unwrap()].bx.y1);
                rows.get_mut(&old).unwrap().retain(|&g| g != k);
                open[k].push(i);
                k
            }
            None => {
                open.push(vec![i]);
                open.len() - 1
            }
        };
        rows.entry(row).or_default().push(k);
    }
    let mut lines: Vec<Line> = open.iter().map(|g| join(g, &spans)).collect();
    lines.sort_by(|a, b| {
        a.bx.y0
            .total_cmp(&b.bx.y0)
            .then(a.bx.x0.total_cmp(&b.bx.x0))
    });
    PageLines { lines, vertical }
}

fn join(group: &[usize], spans: &[Span]) -> Line {
    let mut bx = spans[group[0]].bx;
    let mut text = String::new();
    let mut weights: Vec<(&str, f32, usize)> = Vec::new();
    let mut prev_x1 = bx.x0;
    for &i in group {
        let s = &spans[i];
        if !text.is_empty()
            && s.bx.x0 - prev_x1 > 1.2
            && !text.ends_with(' ')
            && !s.text.starts_with(' ')
        {
            text.push(' ');
        }
        text.push_str(s.text);
        prev_x1 = s.bx.x1;
        bx = bx.union(&s.bx);
        let n = s.text.chars().count();
        match weights.iter_mut().find(|w| w.0 == s.font && w.1 == s.size) {
            Some(w) => w.2 += n,
            None => weights.push((s.font, s.size, n)),
        }
    }
    let main = weights.iter().max_by_key(|w| w.2).unwrap();
    Line {
        bx,
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        font: main.0.to_string(),
        size: main.1,
    }
}

/// 按纵向分桶的 span 索引，用来判断两段文字是否同一行。
struct SpanIndex<'a, 'b> {
    spans: &'b [Span<'a>],
    buckets: Vec<Vec<usize>>,
}

const BUCKET: f32 = 40.0;

impl<'a, 'b> SpanIndex<'a, 'b> {
    fn new(spans: &'b [Span<'a>]) -> Self {
        let mut buckets: Vec<Vec<usize>> = Vec::new();
        for (i, s) in spans.iter().enumerate() {
            let k = (s.bx.y0.max(0.0) / BUCKET) as usize;
            if buckets.len() <= k {
                buckets.resize_with(k + 1, Vec::new);
            }
            buckets[k].push(i);
        }
        SpanIndex { spans, buckets }
    }

    fn near(&self, y: f32, range: f32) -> impl Iterator<Item = &Span<'a>> {
        let lo = ((y - range).max(0.0) / BUCKET) as usize;
        let hi = (((y + range).max(0.0) / BUCKET) as usize + 1).min(self.buckets.len());
        self.buckets[lo.min(hi)..hi]
            .iter()
            .flatten()
            .map(|&i| &self.spans[i])
    }

    /// x 处是否是附近几行共同的栏首（不是段首缩进位置）。
    fn column_start(&self, b: &Span) -> bool {
        let (mut at, mut left_of) = (0, 0);
        for s in self.near(b.bx.y0, 120.0) {
            if (s.bx.y0 - b.bx.y0).abs() < 2.0 || (s.size - b.size).abs() > 1.3 {
                continue;
            }
            let dx = b.bx.x0 - s.bx.x0;
            if dx.abs() < 0.8 {
                at += 1;
            } else if (7.5..=12.0).contains(&dx) {
                left_of += 1;
            }
        }
        at >= 4 && left_of < at
    }

    fn body_column_below(&self, b: &Span) -> bool {
        self.near(b.bx.y1 + 100.0, 100.0)
            .filter(|s| s.size < 10.0 && s.bx.y0 > b.bx.y1 && (s.bx.x0 - b.bx.x0).abs() < 0.8)
            .count()
            >= 3
    }

    fn same_line(&self, a: &Span, b: &Span) -> bool {
        let size = a.size.min(b.size);
        let gap = b.bx.x0 - a.bx.x1;
        // 跳转行靠右排，左边隔着空白的一定是别栏的字
        if (b.text.starts_with("Please turn")
            || b.text.starts_with("Continued from")
            || a.text.starts_with("Continued from"))
            && gap > size * 0.35
        {
            return false;
        }
        if size > 11.0 {
            // 并排两个标题之间正好是栏间距，看下面的正文从哪里起栏
            if gap > size * 0.2 && gap >= 8.0 && self.body_column_below(b) {
                return false;
            }
            return gap <= size * 0.45;
        }
        if gap <= size * 0.35 {
            return true;
        }
        let kicker = |t: &str| !t.chars().any(char::is_lowercase) && t.len() > 4;
        if gap >= 7.0 && family(a.font) != family(b.font) && (kicker(a.text) || kicker(b.text)) {
            return false;
        }
        if gap > 60.0 || self.column_start(b) {
            return false;
        }
        // 邻行有文字把整个空隙盖住 → 是同一栏里的词距
        let covered = self.near(b.bx.y0, 40.0).any(|s| {
            let dy = (s.bx.y0 - b.bx.y0).abs();
            dy > 3.0
                && dy <= 32.0
                && (s.size - size).abs() < size * 0.2
                && (stem(s.font) == stem(a.font) || stem(s.font) == stem(b.font))
                && s.bx.x0 < a.bx.x1 - 2.0
                && s.bx.x1 > b.bx.x0 + 2.0
        });
        covered || gap <= size * 0.9
    }
}
