//! 按字号分布认出正文，再给每一行定角色。

use crate::geom::Bx;
use crate::lines::{Line, PageLines, family};
use std::collections::{HashMap, HashSet};

pub(crate) struct Profile {
    /// 全期最常见的正文字号
    pub body_size: f32,
    /// 正文用的字体族（由成栏长段落推断，不写死字体名）
    pub families: HashSet<String>,
}

/// 上下紧挨、左右对得上的一叠行。返回每叠的行下标。
pub(crate) fn stacks(lines: &[Line], pick: &[usize], same_family: bool) -> Vec<Vec<usize>> {
    let mut order = pick.to_vec();
    order.sort_by(|&a, &b| {
        let (a, b) = (&lines[a].bx, &lines[b].bx);
        a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0))
    });
    let mut out: Vec<Vec<usize>> = Vec::new();
    for i in order {
        let l = &lines[i];
        let best = out
            .iter()
            .enumerate()
            .filter_map(|(k, s)| {
                let last = &lines[*s.last().unwrap()];
                let gap = l.bx.y0 - last.bx.y1;
                // 绕图排版时相邻行可能错开，所以和上两行一起比
                let near = s
                    .iter()
                    .rev()
                    .take(3)
                    .map(|&j| l.bx.x_overlap_ratio(&lines[j].bx))
                    .fold(f32::MIN, f32::max);
                let ok = (-4.0..=4.5).contains(&gap)
                    && near > 0.55
                    && (l.size - last.size).abs() < 0.7
                    && (!same_family || l.family() == last.family());
                ok.then_some((k, near))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((k, _)) => out[k].push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

pub(crate) fn profile(pages: &[PageLines]) -> Profile {
    let mut sizes: HashMap<i32, usize> = HashMap::new();
    for l in pages.iter().flat_map(|p| &p.lines) {
        if (7.5..=11.0).contains(&l.size) {
            *sizes.entry((l.size * 10.0).round() as i32).or_default() += l.text.len();
        }
    }
    let body_size = sizes
        .into_iter()
        .max_by_key(|e| (e.1, -e.0))
        .map_or(8.4, |e| e.0 as f32 / 10.0);

    let mut chars: HashMap<String, usize> = HashMap::new();
    let mut longest: HashMap<String, usize> = HashMap::new();
    let mut total = 0usize;
    for p in pages {
        let pick: Vec<usize> = (0..p.lines.len())
            .filter(|&i| body_sized(p.lines[i].size, body_size))
            .collect();
        for s in stacks(&p.lines, &pick, true) {
            let fam = family(&p.lines[s[0]].font).to_string();
            let n: usize = s.iter().map(|&i| p.lines[i].text.len()).sum();
            total += n;
            *chars.entry(fam.clone()).or_default() += n;
            let e = longest.entry(fam).or_default();
            *e = (*e).max(s.len());
        }
    }
    let families = chars
        .into_iter()
        .filter(|(f, n)| *n * 100 >= total && longest[f] >= 12)
        .map(|(f, _)| f)
        .collect();
    Profile {
        body_size,
        families,
    }
}

/// 一版自己的字号、字体和栏宽分布。
pub(crate) struct PageType {
    /// 本版最常见的正文字号
    pub size: f32,
    /// 正文行最常见的宽度
    pub column: f32,
    /// 占本版正文四分之一以上的字体族
    main: HashSet<String>,
}

impl PageType {
    pub fn new<'a>(body: impl Iterator<Item = &'a Line>, p: &Profile) -> Self {
        let mut sizes: HashMap<i32, usize> = HashMap::new();
        let mut widths: HashMap<i32, usize> = HashMap::new();
        let mut faces: HashMap<&str, usize> = HashMap::new();
        for l in body {
            let n = l.text.len();
            *sizes.entry((l.size * 10.0).round() as i32).or_default() += n;
            *widths.entry((l.bx.w() / 2.0).round() as i32).or_default() += 1;
            *faces.entry(l.family()).or_default() += n;
        }
        let total: usize = faces.values().sum();
        let mode = |m: HashMap<i32, usize>| m.into_iter().max_by_key(|e| (e.1, e.0)).map(|e| e.0);
        PageType {
            size: mode(sizes).map_or(p.body_size, |s| s as f32 / 10.0),
            column: mode(widths).map_or(0.0, |w| w as f32 * 2.0),
            main: faces
                .into_iter()
                .filter(|(_, n)| n * 4 >= total)
                .map(|(f, _)| f.to_string())
                .collect(),
        }
    }

    pub fn is_main(&self, l: &Line) -> bool {
        self.main.contains(l.family())
    }
}

pub(crate) fn body_sized(size: f32, body: f32) -> bool {
    size > body - 0.45 && size < body + 1.35
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Role {
    Body,
    /// 标题级大字
    Display,
    /// 介于正文和标题之间：导语、引语、小标题、短讯标题
    Mid,
    Byline,
    /// "Please turn to page X"
    TurnTo(String),
    /// "Continued from page X"
    From(String),
    DropCap,
    /// 版眉上的版块名
    Banner,
    /// 小字：图表、脚注、表格
    Small,
    /// 正文字号但不是正文字体：图片说明等
    Other,
    Junk,
}

pub(crate) fn role(l: &Line, p: &Profile) -> Role {
    let t = l.text.trim();
    let lower = t.to_ascii_lowercase();
    if l.bx.y1 < 41.0 && l.size < 16.0 {
        return Role::Junk;
    }
    if let Some(rest) = lower.strip_prefix("please turn to") {
        return Role::TurnTo(page_ref(rest));
    }
    if let Some(rest) = lower.strip_prefix("continued from")
        && t.len() < 40
    {
        return Role::From(page_ref(rest));
    }
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    if l.size >= 19.0 && letters == 1 && t.chars().count() <= 3 {
        return Role::DropCap;
    }
    // 全大写的大字是版眉、栏目名，不是文章标题
    let lowercase = t.chars().filter(|c| c.is_lowercase()).count();
    // 允许 "McLEAN" 里那个小写
    if l.size >= 17.0 && letters > 2 && lowercase * 8 < letters {
        return Role::Banner;
    }
    if l.size >= 15.5 {
        return Role::Display;
    }
    if lower.starts_with("by ")
        && l.size < 11.0
        && (!p.families.contains(l.family()) || l.font.contains("Italic"))
        && t.chars().nth(3).is_some_and(char::is_uppercase)
        && t.len() < 90
    {
        return Role::Byline;
    }
    if l.size >= p.body_size + 1.35 {
        return Role::Mid;
    }
    if l.size <= p.body_size - 0.45 {
        return Role::Small;
    }
    if p.families.contains(l.family()) {
        Role::Body
    } else {
        Role::Other
    }
}

/// "pagea9"、" page r4"、"pageone" → 版号；"the next page" → "+1"；认不出给空串。
fn page_ref(rest: &str) -> String {
    let s: String = rest.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    match s.as_str() {
        "thenextpage" => return "+1".into(),
        "thepriorpage" => return "-1".into(),
        _ => {}
    }
    let s = s.strip_prefix("page").unwrap_or(&s);
    if s == "one" {
        return "A1".into();
    }
    let ok = s.len() <= 4 && s.chars().any(|c| c.is_ascii_digit());
    if ok {
        s.to_ascii_uppercase()
    } else {
        String::new()
    }
}

/// 合并几行的外框。
pub(crate) fn bound<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Option<Bx> {
    lines.into_iter().map(|l| l.bx).reduce(|a, b| a.union(&b))
}
