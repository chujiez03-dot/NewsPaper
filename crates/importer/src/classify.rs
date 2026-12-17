//! 版号、页面分类、乱码检测。

use crate::pdf::Glyph;
use duibao_contracts::page::{PageKind, TextLine};

/// 道琼斯编辑部专用字体；广告页除页眉外基本不用。
fn is_editorial(font: &str) -> bool {
    ["Exchange", "Retina", "Escrow"]
        .iter()
        .any(|f| font.contains(f))
}

const COMMON: [&str; 16] = [
    "the", "of", "and", "to", "a", "in", "for", "is", "on", "that", "with", "at", "by", "from",
    "as", "it",
];

/// 文字层解码出来的不是正常英文。
pub(crate) fn is_garbled(text: &str) -> bool {
    let total = text.chars().filter(|c| !c.is_whitespace()).count();
    if total < 50 {
        return false;
    }
    let bad = text
        .chars()
        .filter(|c| matches!(c, '\u{fffd}' | '\u{80}'..='\u{9f}'))
        .count();
    if bad * 10 > total {
        return true;
    }
    // 整体移位的编码全是可打印字符，只能靠常用词比例识别
    let (mut count, mut common, mut letters) = (0, 0, 0);
    for word in text.split_whitespace() {
        let w = word
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_lowercase();
        count += 1;
        common += usize::from(COMMON.contains(&w.as_str()));
        letters += w.chars().filter(char::is_ascii_lowercase).count();
    }
    // 数字表格本来就没什么词，不算乱码
    count >= 60 && letters * 2 > total && common * 100 < count * 4
}

/// 纯填字页的正文字符数接近 0；同版有一篇专题或续文的页面至少上千。
const CROSSWORD_BODY_MAX: usize = 1000;

/// 纯行情页的 Exchange 正文字符数不超过一百（样张实测最多 82）；
/// 同版有整篇文章或续文的页面至少三千以上（实测 3593–7681）。
const DATA_BODY_MAX: usize = 2000;

pub(crate) fn classify(glyphs: &[Glyph], text: &str) -> PageKind {
    let visible = || glyphs.iter().filter(|g| g.ch != ' ' && g.rotation == 0.0);
    let total = visible().count();
    let editorial = visible().filter(|g| is_editorial(&g.font)).count();
    let tiny = visible()
        .filter(|g| g.size <= 7.5 && g.font.contains("Retina"))
        .count();
    let digits = visible().filter(|g| g.ch.is_ascii_digit()).count();

    // 填字游戏常和一篇文章同版，有大量正文的仍算新闻页
    let body = visible().filter(|g| g.font.contains("Exchange")).count();

    // 行情表常和一篇文章（或续文）同版：正文字数达到 DATA_BODY_MAX 的不算数据页
    if tiny * 2 > total && digits * 20 > total * 3 && body < DATA_BODY_MAX {
        PageKind::Data
    } else if is_crossword(text) && body < CROSSWORD_BODY_MAX {
        PageKind::Other
    } else if editorial >= 400 {
        PageKind::News
    } else {
        PageKind::Ad
    }
}

fn is_crossword(text: &str) -> bool {
    let has = |word| text.lines().any(|l| l.trim() == word);
    has("Across") && has("Down")
}

/// 版号形如 A1、B12、R6；插页在后面加字母，如 A6A。
fn is_label(s: &str) -> bool {
    let mut chars = main_label(s).chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && (1..=2).contains(&chars.as_str().len())
        && chars.all(|c| c.is_ascii_digit())
}

/// 去掉插页的字母后缀："A6A" → "A6"。
fn main_label(s: &str) -> &str {
    s.strip_suffix(|c: char| c.is_ascii_uppercase())
        .unwrap_or(s)
}

/// 在页眉里找 "A2 | Wednesday, … 2026" 或 "… 2026 | A3"。
/// 只认带日期和竖线的那一行：版面首页导读里的 "… account access B9" 不是本页版号。
pub(crate) fn label(lines: &[TextLine]) -> Option<String> {
    lines
        .iter()
        .filter(|l| l.rect.y < 130.0)
        .map(|l| l.spans.iter().map(|s| s.text.as_str()).collect::<String>())
        .filter(|t| t.contains('|') && t.contains(", 20"))
        .find_map(|t| {
            t.split('|')
                .map(str::trim)
                .find(|p| is_label(p))
                .map(str::to_string)
        })
}

/// 读不出的版号按前一页顺推，并保证不重复（library.db 要求唯一）。
pub(crate) fn unique_label(found: Option<String>, used: &[String]) -> String {
    let taken = |s: &str| used.iter().any(|u| u == s);
    if let Some(label) = found.filter(|l| !taken(l)) {
        return label;
    }
    let next = match used.last() {
        None => Some("A1".to_string()),
        Some(prev) if is_label(prev) => {
            let (letter, n) = main_label(prev).split_at(1);
            n.parse::<u32>().ok().map(|n| format!("{letter}{}", n + 1))
        }
        Some(_) => None,
    };
    next.filter(|l| !taken(l))
        .unwrap_or_else(|| format!("P{}", used.len() + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use duibao_contracts::common::Rect;

    fn glyphs(text: &str, font: &str, size: f32) -> Vec<Glyph> {
        text.chars()
            .map(|ch| Glyph {
                ch,
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 4.0,
                    height: size,
                },
                font: font.into(),
                size,
                color: [0; 3],
                rotation: 0.0,
            })
            .collect()
    }

    #[test]
    fn page_kinds() {
        let kind = |text: &str, font, size| classify(&glyphs(text, font, size), text);
        let news = "the market fell on Tuesday ".repeat(40);
        assert_eq!(kind(&news, "ExchangeBook", 8.5), PageKind::News);
        let data = "IBM 123.45 -0.67 ".repeat(100);
        assert_eq!(kind(&data, "DJ5RetinaNr-Light", 5.0), PageKind::Data);
        let ad = "Buy one today ".repeat(60);
        assert_eq!(kind(&ad, "Gotham-Book", 9.5), PageKind::Ad);
        assert_eq!(
            classify(&glyphs(&news, "DJ5RetinaNr", 8.5), "Across\nDown\n"),
            PageKind::Other
        );
    }

    #[test]
    fn crossword_page_with_real_articles_stays_news() {
        let across = "\nAcross\nDown\n";
        // 同版有一篇较长的文章（比旧阈值 3000 少，比纯填字页多得多）
        let article = "the market fell on Tuesday ".repeat(120);
        let mixed = format!("{article}{across}");
        let g = glyphs(&mixed, "ExchangeBook", 8.5);
        assert!(g.iter().filter(|g| g.ch != ' ').count() < 3000);
        assert_eq!(classify(&g, &mixed), PageKind::News);
        // 纯填字页：只有提示语
        let clues = "Spill the beans ".repeat(20);
        let puzzle = format!("{clues}{across}");
        let g = glyphs(&puzzle, "ExchangeBook", 8.5);
        assert_eq!(classify(&g, &puzzle), PageKind::Other);
    }

    fn mixed(article_repeats: usize) -> (Vec<Glyph>, String) {
        let article = "the market fell on Tuesday ".repeat(article_repeats);
        let table = "IBM 123.45 -0.67 ".repeat(1500);
        let mut g = glyphs(&article, "ExchangeBook", 8.5);
        g.extend(glyphs(&table, "DJ5RetinaNr-Light", 5.0));
        (g, format!("{article}\n{table}"))
    }

    #[test]
    fn data_page_with_a_real_article_is_news() {
        // 约 4000 个正文字符加一大块小字行情表
        let (g, text) = mixed(200);
        assert_eq!(classify(&g, &text), PageKind::News);
    }

    #[test]
    fn data_page_with_only_a_little_body_text_stays_data() {
        // 表头、小标题之类的少量正文（约 700 字符）不改变判断
        let (g, text) = mixed(30);
        assert_eq!(classify(&g, &text), PageKind::Data);
    }

    #[test]
    fn shifted_encoding_is_garbled() {
        let bad = "ulqjlqj uhdo ydoxh wr rxu folhqwv ".repeat(20);
        assert!(is_garbled(&bad));
        let good = "bringing real value to our clients in the world and at home ".repeat(20);
        assert!(!is_garbled(&good));
    }

    #[test]
    fn labels_stay_unique() {
        let used = vec!["A1".to_string(), "A2".to_string()];
        assert_eq!(unique_label(Some("A5".into()), &used), "A5");
        assert_eq!(unique_label(None, &used), "A3");
        assert_eq!(unique_label(Some("A2".into()), &used), "A3");
        assert_eq!(unique_label(None, &[]), "A1");
    }

    #[test]
    fn inserted_pages_keep_their_suffix() {
        let header = |text: &str| {
            let rect = Rect {
                x: 0.0,
                y: 20.0,
                width: 160.0,
                height: 8.0,
            };
            label(&[TextLine {
                rect,
                spans: vec![duibao_contracts::page::TextSpan {
                    text: text.into(),
                    rect,
                    font: String::new(),
                    size_pt: 8.0,
                    color: String::new(),
                    rotation_deg: 0.0,
                }],
            }])
        };
        assert_eq!(
            header("Monday, March 2, 2026 | A6A").as_deref(),
            Some("A6A")
        );
        assert_eq!(
            header("A12B | Monday, March 2, 2026").as_deref(),
            Some("A12B")
        );
        assert_eq!(header("Monday, March 2, 2026 | A6AB"), None);

        let mut used = vec!["A6".to_string()];
        for found in ["A6A", "A6B", "A7"] {
            used.push(unique_label(Some(found.into()), &used));
        }
        assert_eq!(used, ["A6", "A6A", "A6B", "A7"]);
        assert_eq!(unique_label(None, &used[..3]), "A7");
    }
}
