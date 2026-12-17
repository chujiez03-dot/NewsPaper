//! 词典库的建库：`examples/build_dict.rs` 读 CSV 喂给这里，测试用自编词条喂给这里。

use crate::dict::Result;
use rusqlite::{Connection, params};
use std::path::Path;

/// ECDICT 的一行（字段同 CSV 表头，只取用得到的）。
#[derive(Debug, Default, Clone)]
pub struct Row {
    pub word: String,
    pub phonetic: String,
    pub definition: String,
    pub translation: String,
    pub collins: u8,
    pub oxford: bool,
    pub tag: String,
    pub bnc: u32,
    pub frq: u32,
    pub exchange: String,
}

impl Row {
    /// 有词频、考试标签或星级的词条（含短语），以及所有带中文释义的单个词。
    fn keep(&self) -> bool {
        let common =
            self.bnc > 0 || self.frq > 0 || self.collins > 0 || self.oxford || !self.tag.is_empty();
        common
            || (!self.translation.is_empty()
                && !self.word.contains(' ')
                && self.word.chars().any(|c| c.is_ascii_alphabetic()))
    }
}

/// 写一个新的词典库，已存在的会被覆盖。返回词条数。
pub fn build(path: &Path, rows: impl IntoIterator<Item = Row>) -> Result<usize> {
    let _ = std::fs::remove_file(path);
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = OFF;
         CREATE TABLE words (
           word TEXT PRIMARY KEY, phonetic TEXT, definition TEXT, translation TEXT,
           collins INTEGER, oxford INTEGER, tag TEXT, bnc INTEGER, frq INTEGER, exchange TEXT
         ) WITHOUT ROWID;
         CREATE TABLE forms (form TEXT, lemma TEXT, PRIMARY KEY (form, lemma)) WITHOUT ROWID;",
    )?;
    let tx = conn.transaction()?;
    let mut count = 0;
    {
        let mut word = tx.prepare(
            "INSERT OR IGNORE INTO words VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )?;
        let mut form = tx.prepare("INSERT OR IGNORE INTO forms VALUES (?1,?2)")?;
        for r in rows.into_iter().filter(Row::keep) {
            // CSV 里的换行是字面的 \n
            let lines = |s: &str| s.replace("\\r", "").replace("\\n", "\n");
            count += word.execute(params![
                r.word,
                r.phonetic,
                lines(&r.definition),
                lines(&r.translation),
                r.collins,
                r.oxford,
                r.tag,
                r.bnc,
                r.frq,
                r.exchange,
            ])?;
            // p 过去式 d 过去分词 i 现在分词 3 三单 r 比较级 t 最高级 s 复数
            for (kind, value) in r.exchange.split('/').filter_map(|p| p.split_once(':')) {
                if matches!(kind, "p" | "d" | "i" | "3" | "r" | "t" | "s") && value != r.word {
                    form.execute(params![value, r.word])?;
                }
            }
        }
    }
    tx.commit()?;
    conn.execute_batch("VACUUM;")?;
    Ok(count)
}
