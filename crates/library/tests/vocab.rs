mod common;

use common::{DATE, article, import, open};
use duibao_contracts::SCHEMA_SQL;
use duibao_library::{Library, NewContext, VocabQuery, VocabSchedule};
use rusqlite::Connection;

const TEXT: &str = "The tide rose early. Boats waited by the pier.";

fn context(article_id: i64, pid: &str, sentence: &str) -> NewContext {
    NewContext {
        article_id,
        pid: pid.into(),
        offset_cp: 4,
        surface: "tide".into(),
        sentence: sentence.into(),
    }
}

fn all(keyword: &str) -> VocabQuery {
    VocabQuery {
        keyword: keyword.into(),
        offset: 0,
        limit: 50,
    }
}

fn setup() -> (tempfile::TempDir, Library, i64, i64) {
    let (dir, mut lib) = open();
    let articles = [article("A1-tides", "Tides", &[TEXT])];
    let issue = import(&dir, &mut lib, "一", DATE, &articles);
    let article_id = lib.find_article(DATE, "A1-tides").unwrap().unwrap();
    (dir, lib, issue, article_id)
}

#[test]
fn lookups_count_without_joining_the_book() {
    let (_dir, lib) = open();
    assert_eq!(lib.record_lookup("Tide", Some("潮")).unwrap().lookup_count, 1);
    let again = lib.record_lookup("tide", None).unwrap();
    assert_eq!((again.lookup_count, again.in_book), (2, false));
    assert_eq!(again.meaning.as_deref(), Some("潮"));
    assert_eq!(lib.vocab_page(&all("")).unwrap().total, 0);
    assert!(lib.record_lookup("  ", None).is_err());
}

#[test]
fn add_remove_restore() {
    let (_dir, mut lib, issue, article_id) = setup();
    lib.record_lookup("tide", Some("潮汐")).unwrap();
    let c = context(article_id, "p1", "The tide rose early.");
    let id = lib.add_word("tide", None, Some(&c)).unwrap();
    assert_eq!(lib.add_word("Tide", None, Some(&c)).unwrap(), id);

    let page = lib.vocab_page(&all("潮")).unwrap();
    assert_eq!((page.total, page.due), (1, 1));
    let found = page.items[0].context.as_ref().unwrap();
    assert_eq!(
        (found.article_id, found.issue_id, found.pid.as_deref()),
        (Some(article_id), Some(issue), Some("p1"))
    );
    assert_eq!(found.source.title.as_deref(), Some("Tides"));
    assert_eq!(lib.vocab_contexts(id).unwrap().len(), 1, "同一句只记一次");
    assert_eq!(lib.vocab_page(&all("%")).unwrap().total, 0);

    lib.remove_word(id).unwrap();
    assert_eq!(lib.vocab_page(&all("")).unwrap().total, 0);
    assert_eq!(lib.due_words(10).unwrap().len(), 0);
    lib.restore_word(id).unwrap();
    assert_eq!(lib.due_words(10).unwrap()[0].word.lookup_count, 1);
    assert!(lib.remove_word(999).is_err());
    assert!(
        lib.add_word("pier", None, Some(&context(article_id, "p9", "x")))
            .is_err(),
        "段落不存在"
    );
}

#[test]
fn review_moves_the_due_time() {
    let (_dir, mut lib) = open();
    let id = lib.add_word("pier", Some("码头"), None).unwrap();
    let next = VocabSchedule {
        ease: 2.3,
        interval_days: 3,
        repetitions: 2,
        due_at: "2999-01-01T00:00:00Z".into(),
    };
    lib.review_word(id, 2, &next).unwrap();
    assert!(lib.due_words(10).unwrap().is_empty());
    let word = lib.vocab_word(id).unwrap();
    assert_eq!((word.interval_days, word.repetitions), (3, 2));
    // 移出再加回来，复习进度还在
    lib.remove_word(id).unwrap();
    lib.add_word("pier", None, None).unwrap();
    assert_eq!(lib.vocab_word(id).unwrap().due_at.unwrap(), next.due_at);
    assert!(lib.review_word(999, 0, &next).is_err());
}

#[test]
fn source_survives_deleting_and_reimporting() {
    let (dir, mut lib, issue, article_id) = setup();
    let c = context(article_id, "p1", "Boats waited by the pier.");
    let id = lib.add_word("boat", None, Some(&c)).unwrap();
    lib.delete_issue(issue).unwrap();
    let gone = lib.vocab_contexts(id).unwrap().remove(0);
    assert_eq!((gone.article_id, gone.pid), (None, None));
    assert_eq!(gone.sentence, "Boats waited by the pier.");

    // 再导入后按出处对回去，段落号变了也找得到
    let articles = [article("A1-tides", "Tides", &["A new first line.", TEXT])];
    import(&dir, &mut lib, "二", DATE, &articles);
    let back = lib.vocab_contexts(id).unwrap().remove(0);
    assert!(back.article_id.is_some());
    assert_eq!(back.pid.as_deref(), Some("p2"));
}

/// 生词表版本 1 就有：旧库直接打开，原有数据还在，生词功能可用。
#[test]
fn version_1_library_opens_with_data_intact() {
    let dir = tempfile::tempdir().unwrap();
    let conn = Connection::open(dir.path().join("library.db")).unwrap();
    conn.execute_batch(SCHEMA_SQL).unwrap();
    conn.execute_batch(
        "INSERT INTO settings VALUES ('ui.zoom', '1.3');
         INSERT INTO vocab (lemma, meaning, lookup_count, in_book, due_at, created_at, updated_at)
         VALUES ('harbor', '港口', 4, 1, '2030-01-01T00:00:00Z',
                 '2030-01-01T00:00:00Z', '2030-01-01T00:00:00Z');",
    )
    .unwrap();
    drop(conn);

    let lib = Library::open(dir.path()).unwrap();
    assert_eq!(lib.setting("ui.zoom").unwrap().unwrap(), 1.3);
    let page = lib.vocab_page(&all("harbor")).unwrap();
    assert_eq!(page.items[0].word.lookup_count, 4);
    assert_eq!(lib.record_lookup("Harbor", None).unwrap().lookup_count, 5);
}
