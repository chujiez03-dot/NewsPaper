//! `build_dict <ecdict.csv> <ecdict.db>`，由 fetch-ecdict.ps1 调用。

use duibao_learn::{DictRow, build_dict};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [csv_path, db_path] = args.as_slice() else {
        return Err("用法：build_dict <ecdict.csv> <ecdict.db>".into());
    };
    let mut reader = csv::Reader::from_path(csv_path)?;
    let header = reader.headers()?.clone();
    let column = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("CSV 缺少列 {name}"))
    };
    let [word, phonetic, definition, translation, collins, oxford, tag, bnc, frq, exchange] = [
        column("word")?,
        column("phonetic")?,
        column("definition")?,
        column("translation")?,
        column("collins")?,
        column("oxford")?,
        column("tag")?,
        column("bnc")?,
        column("frq")?,
        column("exchange")?,
    ];
    let mut broken = None;
    let rows = reader.records().map_while(|r| match r {
        Ok(r) => Some(r),
        Err(e) => {
            broken = Some(e);
            None
        }
    });
    let rows = rows.map(|r| {
        let text = |i: usize| r.get(i).unwrap_or_default().to_string();
        let number = |i: usize| r.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
        DictRow {
            word: text(word),
            phonetic: text(phonetic),
            definition: text(definition),
            translation: text(translation),
            collins: number(collins) as u8,
            oxford: number(oxford) > 0,
            tag: text(tag),
            bnc: number(bnc),
            frq: number(frq),
            exchange: text(exchange),
        }
    });
    let count = build_dict(Path::new(db_path), rows)?;
    if let Some(e) = broken {
        let _ = std::fs::remove_file(db_path);
        return Err(e.into());
    }
    let size = std::fs::metadata(db_path)?.len() / 1_000_000;
    println!("写入 {count} 个词条，{size} MB：{db_path}");
    Ok(())
}
