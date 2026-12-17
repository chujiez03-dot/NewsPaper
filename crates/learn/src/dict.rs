//! 离线查词：第一次查的时候才打开词典库，之后按索引取单条。

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("词典还没有安装（运行 crates/learn/fetch-ecdict.ps1）")]
    Missing,
    #[error("读词典失败：{0}")]
    Db(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// 按 BNC / COCA 词频排名分的三档。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    /// 前 3000 或牛津 3000
    Common,
    /// 3001–10000
    Medium,
    Rare,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub word: String,
    pub phonetic: String,
    pub translation: String,
    pub definition: String,
    /// 柯林斯星级 0–5
    pub collins: u8,
    /// 考试标签，如 "高考"
    pub exams: Vec<&'static str>,
    pub frequency: Frequency,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lookup {
    /// 原形的词条
    pub entry: Entry,
    /// 原词自己也有词条且和原形不同（left 之于 leave）
    pub surface: Option<Entry>,
}

pub struct Dictionary {
    path: PathBuf,
    conn: Mutex<Option<Connection>>,
}

const EXAMS: [(&str, &str); 8] = [
    ("zk", "中考"),
    ("gk", "高考"),
    ("cet4", "四级"),
    ("cet6", "六级"),
    ("ky", "考研"),
    ("toefl", "托福"),
    ("ielts", "雅思"),
    ("gre", "GRE"),
];

fn frequency(oxford: bool, bnc: u32, frq: u32) -> Frequency {
    match [bnc, frq].into_iter().filter(|&n| n > 0).min() {
        _ if oxford => Frequency::Common,
        Some(n) if n <= 3000 => Frequency::Common,
        Some(n) if n <= 10000 => Frequency::Medium,
        _ => Frequency::Rare,
    }
}

/// 词条和它 exchange 里写的原形。
fn row(r: &Row) -> rusqlite::Result<(Entry, Option<String>)> {
    let text = |i| Ok::<_, rusqlite::Error>(r.get::<_, Option<String>>(i)?.unwrap_or_default());
    let tag = text(6)?;
    let exchange = text(9)?;
    let lemma = exchange
        .split('/')
        .find_map(|p| p.strip_prefix("0:"))
        .map(str::to_string);
    let entry = Entry {
        word: r.get(0)?,
        phonetic: text(1)?,
        definition: text(2)?,
        translation: text(3)?,
        collins: r.get(4)?,
        exams: EXAMS
            .iter()
            .filter(|(key, _)| tag.split(' ').any(|t| t == *key))
            .map(|&(_, name)| name)
            .collect(),
        frequency: frequency(r.get(5)?, r.get(7)?, r.get(8)?),
    };
    Ok((entry, lemma))
}

fn get(conn: &Connection, word: &str) -> Result<Option<(Entry, Option<String>)>> {
    Ok(conn
        .prepare_cached("SELECT * FROM words WHERE word = ?1")?
        .query_row([word], row)
        .optional()?)
}

/// 原样找，找不到再按小写找。
fn find(conn: &Connection, word: &str) -> Result<Option<(Entry, Option<String>)>> {
    if let Some(found) = get(conn, word)? {
        return Ok(Some(found));
    }
    get(conn, &word.to_lowercase())
}

/// 变形表里指向的原形；有多个时取最常用的。
fn lemma_of(conn: &Connection, form: &str) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT f.lemma FROM forms f JOIN words w ON w.word = f.lemma WHERE f.form = ?1
             ORDER BY CASE WHEN w.frq > 0 THEN w.frq ELSE 1000000 END LIMIT 1",
        )?
        .query_row([form], |r| r.get(0))
        .optional()?)
}

fn lookup_in(conn: &Connection, word: &str) -> Result<Option<Lookup>> {
    let own = find(conn, word)?;
    let lemma = match &own {
        Some((_, lemma @ Some(_))) => lemma.clone(),
        // 自己有词条又没写原形：它就是原形
        Some(_) => None,
        None => match lemma_of(conn, &word.to_lowercase())? {
            Some(l) => Some(l),
            None => None,
        },
    };
    if let Some(lemma) = lemma
        && let Some((entry, _)) = find(conn, &lemma)?
    {
        let surface = own.map(|o| o.0).filter(|s| s.word != entry.word);
        return Ok(Some(Lookup { entry, surface }));
    }
    Ok(own.map(|(entry, _)| Lookup {
        entry,
        surface: None,
    }))
}

/// 去掉首尾标点，弯引号换成直引号，去掉所有格。
pub fn normalize(word: &str) -> String {
    let w = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .replace('’', "'");
    w.strip_suffix("'s").map(str::to_string).unwrap_or(w)
}

impl Dictionary {
    /// 只记路径，不碰文件。
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Dictionary {
            path: path.into(),
            conn: Mutex::new(None),
        }
    }

    pub fn available(&self) -> bool {
        self.path.is_file()
    }

    pub fn lookup(&self, word: &str) -> Result<Option<Lookup>> {
        let mut slot = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            if !self.available() {
                return Err(Error::Missing);
            }
            *slot = Some(Connection::open_with_flags(
                &self.path,
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?);
        }
        let conn = slot.as_ref().expect("刚打开");
        let word = normalize(word);
        if word.is_empty() {
            return Ok(None);
        }
        lookup_in(conn, &word)
    }
}
