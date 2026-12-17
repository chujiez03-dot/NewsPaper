mod common;

use common::*;
use duibao_contracts::article::ParagraphKind;
use duibao_library::{Error, Library, Stage};
use std::fs;

#[test]
fn commit_writes_files_and_reads_back() {
    let (dir, mut lib) = open();
    let mut a = article(
        "A1-hiring",
        "Sample <Topic>",
        &["AI & jobs — “quoted”", "Second"],
    );
    a.subtitle = Some("Deck".into());
    a.paragraphs
        .push(paragraph("p3", ParagraphKind::ListItem, "one"));
    a.paragraphs
        .push(paragraph("p4", ParagraphKind::ListItem, "two"));
    a.figures = vec![figure("f1", None), figure("f2", Some("p3"))];
    let b = article("A1-other", "Other", &["Text"]);
    let id = import(&dir, &mut lib, "pdf", DATE, &[a.clone(), b]);

    let issue_dir = lib.issue_dir(id).unwrap();
    assert!(issue_dir.ends_with("报纸/2026/12/2026-12-16 华尔街日报"));
    assert_eq!(
        fs::read_to_string(issue_dir.join("原版.pdf")).unwrap(),
        "pdf"
    );
    assert!(issue_dir.join("本期.json").exists());
    assert!(!lib.root().join(".导入中").join("x").exists());

    let issue = &lib.issues().unwrap()[0];
    assert_eq!(issue.article_count, 2);
    assert_eq!(
        issue.cover.as_deref(),
        Some("报纸/2026/12/2026-12-16 华尔街日报/页面/A1.thumb.webp")
    );

    let toc = lib.toc(id).unwrap();
    assert_eq!(toc.sections.len(), 1);
    assert_eq!(toc.sections[0].articles[0].slug, "A1-hiring");
    assert_eq!(toc.whats_news.len(), 1);
    assert_eq!(toc.pages.len(), 1);

    let article_id = lib.find_article(DATE, "A1-hiring").unwrap().unwrap();
    assert_eq!(lib.article(article_id).unwrap().article, a);

    let html = fs::read_to_string(lib.article_html(article_id).unwrap()).unwrap();
    assert!(html.contains("<p data-pid=\"p1\">AI &amp; jobs — “quoted”</p>"));
    assert!(html.contains("<h1>Sample &lt;Topic&gt;</h1>"));
    assert!(html.contains("<img src=\"../图片/f1.webp\""));
    // 列表中间插图时列表要先闭合
    let list = html.find("data-pid=\"p3\"").unwrap();
    let image = html.find("data-fid=\"f2\"").unwrap();
    assert!(html[list..image].contains("</ul>"));
    assert_eq!(html.matches("<ul>").count(), html.matches("</ul>").count());
}

#[test]
fn duplicate_file_and_date_conflict() {
    let (dir, mut lib) = open();
    let articles = [article("A1-x", "X", &["Text"])];
    let id = import(&dir, &mut lib, "one", DATE, &articles);

    let pdf = dir.path().join("copy.pdf");
    fs::write(&pdf, "one").unwrap();
    match lib.stage(&pdf).unwrap() {
        Stage::Duplicate { issue_id } => assert_eq!(issue_id, id),
        Stage::New(_) => panic!("应判为重复"),
    }

    fs::write(&pdf, "two").unwrap();
    let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
        panic!("不同内容不应判重");
    };
    let temp = staging.dir().to_path_buf();
    let result = lib.commit(staging, &manifest(DATE, &articles), &articles);
    assert!(matches!(result, Err(Error::DateConflict { issue_id, .. }) if issue_id == id));
    assert!(!temp.exists(), "失败后应清掉临时目录");
    assert_eq!(lib.issues().unwrap().len(), 1);
}

#[test]
fn failed_commit_leaves_nothing() {
    let (dir, mut lib) = open();
    // 段落号重复：数据库约束失败
    let mut bad = article("A1-x", "X", &["a", "b"]);
    bad.paragraphs[1].id = "p1".into();
    let pdf = dir.path().join("in.pdf");
    fs::write(&pdf, "pdf").unwrap();
    let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
        panic!();
    };
    let temp = staging.dir().to_path_buf();
    let articles = [bad];
    assert!(
        lib.commit(staging, &manifest(DATE, &articles), &articles)
            .is_err()
    );
    assert!(!temp.exists());
    assert!(lib.issues().unwrap().is_empty());
    assert!(
        !lib.root()
            .join("报纸/2026/12/2026-12-16 华尔街日报")
            .exists()
    );
}

#[test]
fn delete_moves_to_trash_and_allows_reimport() {
    let (dir, mut lib) = open();
    let articles = [article("A1-x", "X", &["unique wording"])];
    let id = import(&dir, &mut lib, "pdf", DATE, &articles);
    lib.delete_issue(id).unwrap();

    assert!(lib.issues().unwrap().is_empty());
    assert!(
        lib.root()
            .join("回收站/2026-12-16 华尔街日报/原版.pdf")
            .exists()
    );
    let q = duibao_library::SearchQuery {
        text: "unique".into(),
        ..Default::default()
    };
    assert!(lib.search(&q).unwrap().is_empty());
    import(&dir, &mut lib, "pdf", DATE, &articles);
}

#[test]
fn reopen_keeps_data() {
    let (dir, mut lib) = open();
    import(
        &dir,
        &mut lib,
        "pdf",
        DATE,
        &[article("A1-x", "X", &["Text"])],
    );
    let root = lib.root().to_path_buf();
    drop(lib);
    assert_eq!(Library::open(&root).unwrap().issues().unwrap().len(), 1);
    assert!(Library::open("").is_err());
}

#[test]
fn opening_again_keeps_an_import_in_progress_but_cleans_a_dead_one() {
    let (dir, lib) = open();
    let pdf = dir.path().join("in.pdf");
    std::fs::write(&pdf, "content").unwrap();
    let Stage::New(live) = lib.stage(&pdf).unwrap() else {
        panic!()
    };
    // 另一个会话留下的：有会话标记，但没有人占着
    let dead = lib.root().join(".导入中/已死的会话");
    std::fs::create_dir_all(&dead).unwrap();
    std::fs::write(dead.join(".会话"), "").unwrap();
    std::fs::write(dead.join("原版.pdf"), "partial").unwrap();
    // 来历不明的目录：不动
    let stranger = lib.root().join(".导入中/不认识");
    std::fs::create_dir_all(&stranger).unwrap();
    std::fs::write(stranger.join("a.txt"), "x").unwrap();

    let again = duibao_library::Library::open(lib.root()).unwrap();
    assert!(live.pdf().exists(), "正在进行的导入被清掉了");
    assert!(!dead.exists(), "已经结束的会话应当清理");
    assert!(stranger.join("a.txt").exists());
    drop(again);
    drop(live);
}

#[test]
fn a_staged_import_can_still_be_committed_after_a_second_open() {
    let (dir, mut lib) = open();
    let pdf = dir.path().join("in.pdf");
    std::fs::write(&pdf, "content").unwrap();
    let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
        panic!()
    };
    let _second = duibao_library::Library::open(lib.root()).unwrap();
    let articles = [article("A1-x", "X", &["w"])];
    let id = lib
        .commit(staging, &manifest(DATE, &articles), &articles)
        .unwrap();
    let folder = lib.issue_dir(id).unwrap();
    assert!(folder.join("原版.pdf").exists());
    assert!(!folder.join(".会话").exists(), "会话标记不能留在期文件夹里");
}
