//! 从报头读日期、卷号、期号；读不出时用文件名兜底。周末版用周六日期。

pub const PAPER: &str = "The Wall Street Journal";

#[derive(Debug, Clone, PartialEq)]
pub struct IssueInfo {
    pub paper: String,
    /// "2026-12-16"
    pub date: String,
    pub weekend: bool,
    pub volume: Option<String>,
    pub number: Option<String>,
}

const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];
const WEEKDAYS: [&str; 7] = [
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
    "SUNDAY",
];

/// `masthead` 是头版文字；`file_name` 兜底（样张名里带 20261216）。
pub(crate) fn read(masthead: &str, file_name: &str) -> Option<IssueInfo> {
    // 报头常带字间距，去掉所有空白再匹配
    let text: String = masthead
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    let (date, weekend) = masthead_date(&text).or_else(|| {
        let (y, m, d) = date_in_name(file_name)?;
        let day = weekday(y, m, d);
        // 周日按周六归档
        let (y, m, d) = if day == 6 {
            previous_day(y, m, d)
        } else {
            (y, m, d)
        };
        Some((iso(y, m, d), day >= 5))
    })?;
    Some(IssueInfo {
        paper: PAPER.into(),
        date,
        weekend,
        volume: after(&text, "VOL.", |c| "IVXLCDM".contains(c)),
        number: after(&text, "NO.", |c| c.is_ascii_digit()),
    })
}

/// 只认紧跟在星期几后面的日期，避免拿到正文里提到的日子。
fn masthead_date(text: &str) -> Option<(String, bool)> {
    WEEKDAYS.iter().enumerate().find_map(|(day, name)| {
        text.match_indices(name).find_map(|(at, _)| {
            let rest = &text[at + name.len()..];
            let rest = rest.strip_prefix("/SUNDAY").unwrap_or(rest);
            let rest = rest.strip_prefix(',')?;
            let month = MONTHS.iter().position(|m| rest.starts_with(m))?;
            let rest = &rest[MONTHS[month].len()..];
            let d: String = rest.chars().take_while(char::is_ascii_digit).collect();
            // 周末版日期是区间："12-13,2026" 或 "31-NOVEMBER1,2026"
            let tail: String = rest[d.len()..].chars().take(24).collect();
            let y: u32 = tail
                .split(|c: char| !c.is_ascii_digit())
                .find(|p| p.len() == 4 && p.starts_with("20"))?
                .parse()
                .ok()?;
            let d: u32 = d.parse().ok().filter(|d| (1..=31).contains(d))?;
            Some((iso(y, month as u32 + 1, d), day >= 5))
        })
    })
}

fn after(text: &str, marker: &str, keep: impl Fn(char) -> bool) -> Option<String> {
    text.match_indices(marker).find_map(|(at, _)| {
        let value: String = text[at + marker.len()..]
            .chars()
            .take_while(|&c| keep(c))
            .collect();
        (!value.is_empty()).then_some(value)
    })
}

fn date_in_name(name: &str) -> Option<(u32, u32, u32)> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|p| p.len() == 8 && p.starts_with("20"))
        .find_map(|p| {
            let n: u32 = p.parse().ok()?;
            let (y, m, d) = (n / 10000, n / 100 % 100, n % 100);
            ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
        })
}

fn iso(y: u32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// 0 = 周一。
fn weekday(y: u32, m: u32, d: u32) -> u32 {
    const T: [u32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    (y + y / 4 - y / 100 + y / 400 + T[m as usize - 1] + d + 6) % 7
}

fn previous_day(y: u32, m: u32, d: u32) -> (u32, u32, u32) {
    if d > 1 {
        return (y, m, d - 1);
    }
    let (y, m) = if m > 1 { (y, m - 1) } else { (y - 1, 12) };
    let leap = y.is_multiple_of(4) && !y.is_multiple_of(100) || y.is_multiple_of(400);
    let last = match m {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (y, m, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_masthead() {
        let info = read(
            "WEDNESDAY, DECEMBER 16, 2026 ~ VOL. CCLXXXVIII NO. 142",
            "x.pdf",
        )
        .unwrap();
        assert_eq!(info.date, "2026-12-16");
        assert!(!info.weekend);
        assert_eq!(info.volume.as_deref(), Some("CCLXXXVIII"));
        assert_eq!(info.number.as_deref(), Some("142"));
    }

    #[test]
    fn weekend_masthead_uses_saturday() {
        for (text, date) in [
            ("Saturday/Sunday, December 12 - 13, 2026", "2026-12-12"),
            (
                "SATURDAY/SUNDAY, OCTOBER 31 - NOVEMBER 1, 2026",
                "2026-10-31",
            ),
        ] {
            let info = read(text, "x.pdf").unwrap();
            assert_eq!((info.date.as_str(), info.weekend), (date, true));
        }
    }

    #[test]
    fn falls_back_to_file_name() {
        let info = read("on Monday, the Fed met", "wsj_20261216_x.pdf").unwrap();
        assert_eq!((info.date.as_str(), info.weekend), ("2026-12-16", false));
        // 2026-11-01 是周日
        let info = read("", "wsj_20261101.pdf").unwrap();
        assert_eq!((info.date.as_str(), info.weekend), ("2026-10-31", true));
        assert_eq!(read("", "paper.pdf"), None);
    }
}
