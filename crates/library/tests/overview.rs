//! 标注汇总、主题本、批量标签。数据全部手工编造。

mod common;

use common::*;
use duibao_contracts::annotation::{Annotation, Target};
use duibao_library::{AnnotationPage, AnnotationQuery, Library};
use tempfile::TempDir;

const ONE: &str = "Lanterns drifted over the harbor while the ferry waited.";
const TWO: &str = "The orchard keeper counted 40% more pears_this year.";

fn setup() -> (TempDir, Library, i64) {
    let (dir, mut lib) = open();
    let articles = [
        article("A1-harbor", "Harbor Lights", &[ONE]),
        article("A1-orchard", "Orchard Count", &[TWO]),
    ];
    let issue = import(&dir, &mut lib, "pdf", DATE, &articles);

    let mut a = mark("a", "A1-harbor", "p1", ONE, "Lanterns drifted");
    a.tags = vec!["海港".into()];
    a.note_markdown = Some("灯笼的意象".into());
    lib.save_annotation(&a).unwrap();

    let mut b = mark("b", "A1-orchard", "p1", TWO, "40% more pears_this");
    b.tags = vec!["农业".into()];
    b.note_markdown = None;
    b.color.as_mut().unwrap().id = 1;
    b.source.title = Some("Orchard Count".into());
    lib.save_annotation(&b).unwrap();

    let mut c = mark("c", "A1-harbor", "p1", ONE, "the ferry waited");
    c.tags = Vec::new();
    c.note_markdown = None;
    if let Target::Range { anchored, .. } = &mut c.target {
        *anchored = false;
    }
    lib.save_annotation(&c).unwrap();
    (dir, lib, issue)
}

fn ids(page: &AnnotationPage) -> Vec<&str> {
    page.items
        .iter()
        .map(|r| r.annotation.id.as_str())
        .collect()
}

fn find(lib: &Library, q: AnnotationQuery) -> Vec<String> {
    let page = lib.annotation_page(&q).unwrap();
    assert_eq!(page.total as usize, page.items.len());
    ids(&page).iter().map(|s| s.to_string()).collect()
}

fn text(s: &str) -> Option<String> {
    Some(s.into())
}

fn keyword(s: &str) -> AnnotationQuery {
    AnnotationQuery {
        keyword: s.into(),
        ..Default::default()
    }
}

#[test]
fn filters_alone_and_together() {
    let (_dir, lib, _) = setup();
    let q = AnnotationQuery::default;
    assert_eq!(find(&lib, q()), ["a", "c", "b"]);
    assert_eq!(
        find(
            &lib,
            AnnotationQuery {
                color_id: Some(1),
                ..q()
            }
        ),
        ["b"]
    );
    assert_eq!(
        find(
            &lib,
            AnnotationQuery {
                tag: text("海港"),
                ..q()
            }
        ),
        ["a"]
    );
    let issue = AnnotationQuery {
        paper: text(PAPER),
        date: text(DATE),
        ..q()
    };
    assert_eq!(find(&lib, issue.clone()).len(), 3);
    assert!(
        find(
            &lib,
            AnnotationQuery {
                date: text("2000-01-01"),
                ..q()
            }
        )
        .is_empty()
    );
    let article = AnnotationQuery {
        slug: text("A1-harbor"),
        ..issue
    };
    assert_eq!(find(&lib, article.clone()), ["a", "c"]);
    assert_eq!(
        find(
            &lib,
            AnnotationQuery {
                unanchored: true,
                ..article
            }
        ),
        ["c"]
    );

    // 原文、笔记、标题；% 和 _ 按字面匹配；多个词都要有
    assert_eq!(find(&lib, keyword("ferry")), ["c"]);
    assert_eq!(find(&lib, keyword("灯笼")), ["a"]);
    assert_eq!(find(&lib, keyword("orchard")), ["b"]);
    assert_eq!(find(&lib, keyword("40% pears_")), ["b"]);
    assert!(find(&lib, keyword("4_%")).is_empty());
    assert!(find(&lib, keyword("lanterns ferry")).is_empty());
    let both = AnnotationQuery {
        color_id: Some(1),
        ..keyword("lanterns")
    };
    assert!(find(&lib, both).is_empty());
}

#[test]
fn pages_keep_the_total() {
    let (_dir, lib, _) = setup();
    let at = |offset| {
        lib.annotation_page(&AnnotationQuery {
            offset,
            limit: 2,
            ..Default::default()
        })
        .unwrap()
    };
    assert_eq!((at(0).total, ids(&at(0))), (3, vec!["a", "c"]));
    assert_eq!((at(2).total, ids(&at(2))), (3, vec!["b"]));
    assert!(at(4).items.is_empty());
}

#[test]
fn deleted_can_be_listed_and_restored() {
    let (_dir, lib, _) = setup();
    let deleted = || AnnotationQuery {
        deleted: true,
        ..Default::default()
    };
    lib.delete_annotation("a").unwrap();
    assert_eq!(find(&lib, AnnotationQuery::default()), ["c", "b"]);
    assert_eq!(find(&lib, deleted()), ["a"]);
    // 只在已删除标注上的标签和文章仍能选
    let facets = lib.annotation_facets().unwrap();
    assert_eq!(facets.tags, ["农业", "海港"]);
    lib.restore_annotation("a").unwrap();
    assert!(find(&lib, deleted()).is_empty());
    assert_eq!(find(&lib, AnnotationQuery::default()).len(), 3);
}

#[test]
fn deleted_issue_and_reimport_lose_nothing() {
    let (dir, mut lib, issue) = setup();
    lib.delete_color(1).unwrap();
    lib.delete_issue(issue).unwrap();
    let gone = lib.annotation_page(&AnnotationQuery::default()).unwrap();
    assert_eq!(gone.total, 3);
    assert!(
        gone.items
            .iter()
            .all(|r| r.issue_id.is_none() && r.article_id.is_none())
    );
    let facets = lib.annotation_facets().unwrap();
    assert!(facets.colors.iter().any(|c| c.id == 1));
    assert_eq!(facets.issues.len(), 1);
    assert_eq!(facets.articles.len(), 2);

    let again = import(
        &dir,
        &mut lib,
        "pdf",
        DATE,
        &[article("A1-harbor", "Harbor Lights", &[ONE])],
    );
    let back = lib.annotation_page(&AnnotationQuery::default()).unwrap();
    let row = |id: &str| back.items.iter().find(|r| r.annotation.id == id).unwrap();
    assert_eq!(row("a").issue_id, Some(again));
    assert!(row("a").article_id.is_some());
    // 文章没了的仍列出
    assert_eq!(row("b").issue_id, Some(again));
    assert!(row("b").article_id.is_none());
}

#[test]
fn collections_pick_up_new_annotations() {
    let (_dir, mut lib, _) = setup();
    let filter = AnnotationQuery {
        tag: text("海港"),
        deleted: true,
        offset: 50,
        ..Default::default()
    };
    let id = lib.save_collection(0, " 港口 ", &filter).unwrap();
    let saved = lib.collections().unwrap().remove(0);
    assert_eq!(saved.name, "港口");
    assert_eq!(
        saved.filter,
        AnnotationQuery {
            tag: text("海港"),
            ..Default::default()
        }
    );
    assert_eq!(find(&lib, saved.filter.clone()), ["a"]);

    let mut d: Annotation = mark("d", "A1-orchard", "p1", TWO, "orchard keeper");
    d.tags = vec!["海港".into()];
    lib.save_annotation(&d).unwrap();
    assert_eq!(find(&lib, saved.filter.clone()), ["a", "d"]);

    lib.save_collection(id, "改名", &saved.filter).unwrap();
    assert_eq!(lib.collections().unwrap()[0].name, "改名");
    assert!(lib.save_collection(id, "  ", &saved.filter).is_err());
    assert!(lib.save_collection(99, "无", &saved.filter).is_err());
    lib.delete_collection(id).unwrap();
    assert!(lib.collections().unwrap().is_empty());
    assert_eq!(find(&lib, saved.filter), ["a", "d"]);
}

#[test]
fn batch_tagging() {
    let (_dir, mut lib, _) = setup();
    let all: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    assert_eq!(lib.tag_annotations(&all, "海港", true).unwrap(), 2);
    let tagged = AnnotationQuery {
        tag: text("海港"),
        ..Default::default()
    };
    assert_eq!(find(&lib, tagged.clone()), ["a", "c", "b"]);
    // 原有标签还在
    assert_eq!(lib.annotation("b").unwrap().tags, ["农业", "海港"]);
    assert_eq!(lib.tag_annotations(&all[..2], "海港", false).unwrap(), 2);
    assert_eq!(find(&lib, tagged.clone()), ["c"]);
    // 有一条不存在就整批不改
    let bad = vec!["a".to_string(), "nobody".to_string()];
    assert!(lib.tag_annotations(&bad, "海港", true).is_err());
    assert_eq!(find(&lib, tagged), ["c"]);
}

/// 版本 1 的旧库（还没有用过主题本）直接能用，数据不变。
#[test]
fn existing_library_opens_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let db = rusqlite::Connection::open(dir.path().join("library.db")).unwrap();
    db.execute_batch(duibao_contracts::SCHEMA_SQL).unwrap();
    db.execute_batch(
        r#"INSERT INTO annotations (id, scope, note_markdown, source, created_at, updated_at)
           VALUES ('old', 'issue', 'made-up note',
             '{"paper":"Example Daily","date":"2030-01-01","volume":null,"number":null,
               "page_label":null,"section":null,"article_slug":null,"title":null,
               "subtitle":null,"authors":[],"regions":[]}',
             '2030-01-01T00:00:00Z', '2030-01-01T00:00:00Z');"#,
    )
    .unwrap();
    drop(db);

    let lib = Library::open(dir.path()).unwrap();
    assert_eq!(find(&lib, AnnotationQuery::default()), ["old"]);
    lib.save_collection(0, "新的", &keyword("note")).unwrap();
    drop(lib);
    let lib = Library::open(dir.path()).unwrap();
    assert_eq!(lib.collections().unwrap().len(), 1);
    assert_eq!(
        lib.annotation("old").unwrap().note_markdown.as_deref(),
        Some("made-up note")
    );
    let db = rusqlite::Connection::open(dir.path().join("library.db")).unwrap();
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
}

#[test]
fn a_page_of_thousands_is_quick() {
    let (dir, lib, _) = setup();
    let db = rusqlite::Connection::open(dir.path().join("库/library.db")).unwrap();
    db.execute_batch(
        "WITH RECURSIVE k(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM k WHERE x < 5000)
         INSERT INTO annotations (id, scope, issue_id, article_id, color_id, start_pid,
           start_offset, end_pid, end_offset, quote, source, created_at, updated_at)
         SELECT 'n' || x, scope, issue_id, article_id, color_id, start_pid, start_offset,
           end_pid, end_offset, quote, source, created_at, updated_at
         FROM k, annotations WHERE annotations.id = 'a';",
    )
    .unwrap();
    let started = std::time::Instant::now();
    let page = lib
        .annotation_page(&AnnotationQuery {
            offset: 2500,
            ..keyword("lanterns")
        })
        .unwrap();
    lib.annotation_facets().unwrap();
    let took = started.elapsed();
    assert_eq!((page.total, page.items.len()), (5001, 50));
    assert!(took.as_millis() < 1000, "{took:?}");
}
