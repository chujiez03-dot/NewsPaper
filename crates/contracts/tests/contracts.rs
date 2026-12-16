use duibao_contracts::{SCHEMA_SQL, annotation::Annotation, article::Article, issue::IssueManifest, page::PageDocument};
use rusqlite::Connection;
use schemars::{JsonSchema, schema_for};

/// 改了类型后用 `UPDATE_SCHEMAS=1 cargo test -p duibao-contracts` 重新生成。
fn check<T: JsonSchema>(name: &str) {
    let path = format!("{}/../../docs/contracts/{name}.schema.json", env!("CARGO_MANIFEST_DIR"));
    let fresh = serde_json::to_string_pretty(&schema_for!(T)).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMAS").is_some() {
        std::fs::write(&path, &fresh).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(committed == fresh, "{name}.schema.json 与 Rust 类型不一致");
}

#[test]
fn json_schemas_match_types() {
    check::<PageDocument>("page");
    check::<Article>("article");
    check::<IssueManifest>("issue");
    check::<Annotation>("annotation");
}

fn count(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn schema_sql_works() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    db.execute_batch(SCHEMA_SQL).unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM colors"), 6);

    db.execute_batch(
        "INSERT INTO issues(id, paper, date, file_hash, folder, imported_at) VALUES (1,'WSJ','2026-12-16','h','f','t');
         INSERT INTO articles(id, issue_id, slug, title, page_label, section, position, html_path) VALUES (1,1,'A1-x','X','A1','s',0,'p');
         INSERT INTO annotations(id, scope, issue_id, article_id, color_id, note_markdown, source, created_at, updated_at)
           VALUES ('u','article',1,1,1,'就业冻结笔记','{}','t','t');",
    )
    .unwrap();
    let hits = "SELECT count(*) FROM notes_fts WHERE notes_fts MATCH '就业冻'";
    assert_eq!(count(&db, hits), 1);
    db.execute("UPDATE annotations SET note_markdown = '别的内容'", []).unwrap();
    assert_eq!(count(&db, hits), 0);

    // 重新识别版面时删掉文章，标注必须保留
    db.execute("DELETE FROM articles", []).unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM annotations WHERE article_id IS NULL"), 1);
    assert_eq!(count(&db, "SELECT count(*) FROM pragma_foreign_key_check"), 0);
}
