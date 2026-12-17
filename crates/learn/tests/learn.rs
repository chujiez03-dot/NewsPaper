//! 词条全部自编。

use duibao_learn::{
    DictRow, Dictionary, Error, Frequency, Grade, build_dict, schedule, sentence_at,
};
use time::macros::datetime;

fn row(word: &str, translation: &str, frq: u32, exchange: &str) -> DictRow {
    DictRow {
        word: word.into(),
        translation: translation.into(),
        frq,
        exchange: exchange.into(),
        ..DictRow::default()
    }
}

#[test]
fn lookup_and_lemma() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("词典.db");
    let mut hire = row("hire", "雇用\\n租用", 1500, "p:hired/i:hiring/3:hires");
    hire.tag = "cet4 gk".into();
    let count = build_dict(
        &path,
        [
            hire,
            row("hired", "雇用的过去式", 8000, "0:hire/1:p"),
            row("leave", "离开", 200, "p:left"),
            row("left", "左边", 300, "0:leave/1:p"),
            row("lantern", "灯笼", 9000, "s:lanterns"),
            row("zyzzyva", "一种象鼻虫", 0, ""),
            row("take off", "", 0, ""),
        ],
    )
    .unwrap();
    assert_eq!(count, 6, "没有词频的短语不收");

    let dict = Dictionary::new(&path);
    let found = dict.lookup("“Hired,").unwrap().unwrap();
    assert_eq!(found.entry.word, "hire");
    assert_eq!(found.entry.translation, "雇用\n租用");
    assert_eq!(found.entry.exams, ["高考", "四级"]);
    assert_eq!(found.entry.frequency, Frequency::Common);
    assert_eq!(found.surface.unwrap().word, "hired");

    // 自己没有词条的变形走变形表
    let plural = dict.lookup("lantern’s").unwrap().unwrap();
    assert_eq!(plural.entry.word, "lantern");
    let plural = dict.lookup("Lanterns").unwrap().unwrap();
    assert_eq!(plural.entry.word, "lantern");
    assert!(plural.surface.is_none());
    assert_eq!(plural.entry.frequency, Frequency::Medium);

    let left = dict.lookup("left").unwrap().unwrap();
    assert_eq!(left.entry.word, "leave");
    assert_eq!(left.surface.unwrap().translation, "左边");

    assert_eq!(
        dict.lookup("zyzzyva").unwrap().unwrap().entry.frequency,
        Frequency::Rare
    );
    assert!(dict.lookup("qwertyish").unwrap().is_none());
    assert!(dict.lookup("—").unwrap().is_none());
}

#[test]
fn missing_dictionary_is_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("没有.db");
    let dict = Dictionary::new(&path);
    assert!(!dict.available());
    assert!(matches!(dict.lookup("tide"), Err(Error::Missing)));
    assert!(!path.exists());
}

#[test]
fn review_intervals() {
    let now = datetime!(2030-01-01 00:00 UTC);
    let first = schedule(2.5, 0, 0, Grade::Good, now);
    assert_eq!((first.interval_days, first.repetitions), (1, 1));
    assert_eq!(first.due_at, "2030-01-02T00:00:00Z");
    let second = schedule(first.ease, 1, 1, Grade::Good, now);
    assert_eq!(second.interval_days, 3);
    let third = schedule(second.ease, 3, 2, Grade::Good, now);
    assert_eq!(third.interval_days, 8);
    let hard = schedule(2.5, 8, 3, Grade::Hard, now);
    assert_eq!(hard.interval_days, 10);
    let again = schedule(1.3, 8, 3, Grade::Again, now);
    assert_eq!((again.interval_days, again.repetitions), (0, 0));
    assert_eq!(again.ease, 1.3);
    assert_eq!(again.due_at, "2030-01-01T00:10:00Z");
    assert_eq!(schedule(3.0, 300, 9, Grade::Good, now).interval_days, 365);
}

#[test]
fn sentences() {
    let text = "Mr. Lee of the U.S. office left at 3.5 miles. “Is it far?” she asked. It was.";
    let at = |needle: &str| sentence_at(text, text[..text.find(needle).unwrap()].chars().count());
    assert_eq!(at("office"), "Mr. Lee of the U.S. office left at 3.5 miles.");
    assert_eq!(at("far"), "“Is it far?” she asked.");
    assert_eq!(at("was"), "It was.");
    assert_eq!(sentence_at("no stop here", 3), "no stop here");
}
