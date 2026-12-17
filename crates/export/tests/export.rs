//! 导出的端到端测试：真实的 Library（临时目录、自编文章），不用任何样张内容。

mod common;

use common::*;
use duibao_contracts::annotation::Target;
use duibao_export::{Error, export_notes, export_notes_with};
use std::fs;
use std::path::Path;

const SLUG: &str = "A1-harbor-lights";
const TITLE: &str = "Harbor Lights";

fn setup() -> Env {
    let mut e = env(&[
        article(SLUG, TITLE, &[P1, P2]),
        article("A2-orchard", "Orchard Count", &[P2]),
    ]);
    let mut a = mark("a", SLUG, TITLE, "p1", P1, "Lanterns drifted over the harbor", 2);
    a.tags = vec!["海港".into(), "AI".into()];
    a.note_markdown = Some("灯笼的意象，**很重要**".into());
    e.lib.save_annotation(&a).unwrap();
    let b = mark("b", SLUG, TITLE, "p1", P1, "the ferry waited", 3);
    e.lib.save_annotation(&b).unwrap();
    let c = mark("c", "A2-orchard", "Orchard Count", "p1", P2, "40% more pears", 1);
    e.lib.save_annotation(&c).unwrap();
    e
}

fn article_path(out: &Path) -> std::path::PathBuf {
    out.join("2026-12-16 华尔街日报").join("A1 Harbor Lights.md")
}
fn index_path(out: &Path) -> std::path::PathBuf {
    out.join("2026-12-16 华尔街日报.md")
}

fn run(e: &Env) -> duibao_export::Report {
    export_notes(&e.lib, Some(&e.out), NOW).unwrap()
}

#[test]
fn nothing_is_written_without_a_folder() {
    let e = setup();
    assert!(matches!(export_notes(&e.lib, None, NOW), Err(Error::NoFolder)));
    assert!(matches!(export_notes(&e.lib, Some(Path::new("")), NOW), Err(Error::NoFolder)));
    let missing = e.dir.path().join("不存在");
    assert!(matches!(export_notes(&e.lib, Some(&missing), NOW), Err(Error::BadFolder(_))));
    assert!(!missing.exists());
    assert!(files(&e.out).is_empty());
}

#[test]
fn writes_article_and_index_without_the_article_text() {
    let e = setup();
    let report = run(&e);
    assert_eq!((report.created, report.updated, report.skipped.len()), (3, 0, 0));
    assert_eq!(report.annotations, 3);

    let text = read(&article_path(&e.out));
    for expected in [
        "type: wsj-article",
        "paper: \"The Wall Street Journal\"",
        "issue: \"Vol. CCLXXXVIII No. 142\"",
        "page: \"A1\"",
        "title: \"Harbor Lights\"",
        "highlights: 2",
        "tags: [AI, 海港]",
        "source: \"duibao://2026-12-16/A1-harbor-lights\"",
        "## 重点（1）",
        "## 例子（1）",
        "> Lanterns drifted over the harbor\n",
        "[原文](duibao://2026-12-16/A1-harbor-lights/p1#c0-32)",
        "灯笼的意象，**很重要**",
        "颜色：重点 · 标签：#AI #海港 · 2026-12-16",
        "[[2026-12-16 华尔街日报]]",
        "## 我的补充",
        "<!-- duibao:end -->",
    ] {
        assert!(text.contains(expected), "缺少：{expected}\n{text}");
    }
    assert!(!text.contains("SECRET-UNMARKED-SENTENCE"), "不能导出整篇原文");
    assert!(!text.contains('\r'));

    let index = read(&index_path(&e.out));
    assert!(index.contains("type: wsj-issue"));
    assert!(index.contains("[[A1 Harbor Lights]] · 2 条标注"));
    assert!(index.contains("[[A1 Orchard Count]] · 1 条标注"));
    // 一切都在导出文件夹里
    for f in files(&e.out) {
        assert!(f.starts_with(&e.out), "{f:?}");
    }
}

#[test]
fn exporting_twice_gives_identical_files() {
    let e = setup();
    run(&e);
    let first = snapshot(&e.out);
    let again = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((again.created, again.updated, again.emptied, again.unchanged), (0, 0, 0, 3));
    assert_eq!(snapshot(&e.out), first, "内容和修改时间都不能变");
}

#[test]
fn readers_edits_survive_and_app_changes_still_arrive() {
    let mut e = setup();
    run(&e);
    let path = article_path(&e.out);
    let mut text = read(&path);
    text = text.replace("type: wsj-article\n", "type: wsj-article\nrating: 5\n");
    text = text.replace("\ntags: [AI, 海港]", "\ntags: [AI, 海港, 我加的]");
    text.push_str("我在 Obsidian 里写的，\n  **一定不能丢**。\n");
    fs::write(&path, &text).unwrap();

    let mut d = mark("d", SLUG, TITLE, "p2", P2, "counted 40% more pears", 2);
    d.note_markdown = Some("新笔记".into());
    e.lib.save_annotation(&d).unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(report.skipped, []);

    let now = read(&path);
    assert!(now.contains("rating: 5\n"), "读者加的键");
    assert!(now.contains("我加的"), "读者加的标签");
    assert!(now.ends_with("我在 Obsidian 里写的，\n  **一定不能丢**。\n"), "我的补充");
    assert!(now.contains("新笔记"), "新标注已写入");
    assert!(now.contains("highlights: 3"));
    assert!(now.contains("updated: 2026-12-18T10:00:00Z"));
    assert_eq!(now.matches("## 我的补充").count(), 1);
}

#[test]
fn tags_the_app_wrote_go_away_but_the_readers_stay() {
    let mut e = setup();
    run(&e);
    let path = article_path(&e.out);
    let text = read(&path).replace("\ntags: [AI, 海港]", "\ntags: [AI, 海港, 手加]");
    fs::write(&path, text).unwrap();

    // app 里把「AI」从那条标注上去掉，再新增「渡轮」
    let mut a = e.lib.annotation("a").unwrap();
    a.tags = vec!["海港".into(), "渡轮".into()];
    e.lib.save_annotation(&a).unwrap();
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();

    let now = read(&path);
    let line = |key: &str| now.lines().find(|l| l.starts_with(key)).unwrap().to_string();
    assert_eq!(line("tags:"), "tags: [海港, 手加, 渡轮]");
    assert_eq!(line("duibao_tags:"), "duibao_tags: [海港, 渡轮]");
}

#[test]
fn moved_and_renamed_files_are_updated_in_place() {
    let mut e = setup();
    run(&e);
    let old = article_path(&e.out);
    let new_dir = e.out.join("我的整理").join("子文件夹");
    fs::create_dir_all(&new_dir).unwrap();
    let moved = new_dir.join("渡轮的故事.md");
    fs::rename(&old, &moved).unwrap();

    let d = mark("d", SLUG, TITLE, "p2", P2, "counted 40% more pears", 2);
    e.lib.save_annotation(&d).unwrap();
    let before = files(&e.out).len();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(report.created, 0, "不能再新建一份");
    assert_eq!(files(&e.out).len(), before);
    assert!(!old.exists());
    assert!(read(&moved).contains("highlights: 3"));
    // 索引页里的双链跟着新文件名走
    assert!(read(&index_path(&e.out)).contains("[[渡轮的故事]]"));
}

#[test]
fn a_file_changed_while_exporting_is_skipped_and_kept() {
    let mut e = setup();
    run(&e);
    let path = article_path(&e.out);
    let d = mark("d", SLUG, TITLE, "p2", P2, "counted 40% more pears", 2);
    e.lib.save_annotation(&d).unwrap();

    let edit = |p: &Path| {
        if p.ends_with("A1 Harbor Lights.md") {
            let mut t = fs::read_to_string(p).unwrap();
            t.push_str("读者正好在这时保存了\n");
            fs::write(p, t).unwrap();
        }
    };
    let report = export_notes_with(&e.lib, Some(&e.out), LATER, &edit).unwrap();
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].path.ends_with("A1 Harbor Lights.md"));
    assert!(report.skipped[0].reason.contains("被改动"), "{:?}", report.skipped);
    let now = read(&path);
    assert!(now.ends_with("读者正好在这时保存了\n"));
    assert!(!now.contains("highlights: 3"), "没有覆盖");
    let leftovers: Vec<_> = files(&e.out).into_iter().filter(|f| f.extension().is_some_and(|x| x == "tmp")).collect();
    assert_eq!(leftovers, Vec::<std::path::PathBuf>::new(), "临时文件要清掉");

    // 下次导出再处理
    let next = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(next.skipped, []);
    assert!(read(&path).contains("highlights: 3"));
    assert!(read(&path).contains("读者正好在这时保存了"));
}

#[test]
fn deleting_every_annotation_empties_the_block_but_keeps_the_file() {
    let e = setup();
    run(&e);
    let path = article_path(&e.out);
    let mut text = read(&path);
    text.push_str("这是我的补充内容\n");
    fs::write(&path, text).unwrap();

    e.lib.delete_annotation("a").unwrap();
    e.lib.delete_annotation("b").unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((report.emptied, report.skipped.len()), (1, 0));

    let now = read(&path);
    assert!(now.contains("（这篇文章目前没有标注。）"));
    assert!(now.contains("# Harbor Lights"));
    assert!(!now.contains("Lanterns"));
    assert!(now.contains("highlights: 0"));
    assert!(now.contains("tags: []") && now.contains("duibao_tags: []"));
    assert!(now.contains("## 我的补充") && now.ends_with("这是我的补充内容\n"));
    assert!(read(&index_path(&e.out)).contains("[[A1 Orchard Count]]"));
    assert!(!read(&index_path(&e.out)).contains("[[A1 Harbor Lights]]"));

    // 再导出一次不变；撤销删除后内容回来
    let again = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((again.emptied, again.updated, again.created), (0, 0, 0));
    e.lib.restore_annotation("a").unwrap();
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert!(read(&path).contains("Lanterns drifted"));
    assert!(read(&path).ends_with("这是我的补充内容\n"));
}

#[test]
fn a_whole_issue_with_nothing_left_empties_its_index() {
    let e = setup();
    run(&e);
    for id in ["a", "b", "c"] {
        e.lib.delete_annotation(id).unwrap();
    }
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(report.emptied, 3);
    assert!(read(&index_path(&e.out)).contains("（本期目前没有标注。）"));
    assert_eq!(files(&e.out).len(), 3);
}

#[test]
fn damaged_markers_are_not_touched() {
    let mut e = setup();
    run(&e);
    let path = article_path(&e.out);
    let broken = read(&path).replace("<!-- duibao:end -->\n", "");
    fs::write(&path, &broken).unwrap();
    let d = mark("d", SLUG, TITLE, "p2", P2, "counted 40% more pears", 2);
    e.lib.save_annotation(&d).unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].reason.contains("区块标记"));
    assert_eq!(read(&path), broken);
}

#[test]
fn files_that_are_not_ours_are_never_overwritten() {
    let e = setup();
    let dir = e.out.join("2026-12-16 华尔街日报");
    fs::create_dir_all(&dir).unwrap();
    let theirs = dir.join("A1 Harbor Lights.md");
    fs::write(&theirs, "我自己的笔记，没有 duibao_id\n").unwrap();
    let report = run(&e);
    assert_eq!(report.skipped, []);
    assert_eq!(read(&theirs), "我自己的笔记，没有 duibao_id\n");
    assert!(read(&dir.join("A1 Harbor Lights (2).md")).contains("duibao_id"));
    // 再导出仍然认得自己的那份
    let again = run(&e);
    assert_eq!(again.created, 0);
    assert_eq!(files(&e.out).len(), 4);
}

#[test]
fn awkward_titles_make_safe_names_inside_the_folder() {
    let nasty = "What? A/B: \"Test\" <1> | CON *";
    let long = "Long ".repeat(80);
    let mut e = env(&[article("s1", nasty, &[P1]), article("s2", &long, &[P1]), article("s3", "..", &[P1])]);
    for (id, slug, title) in [("1", "s1", nasty), ("2", "s2", long.as_str()), ("3", "s3", "..")] {
        e.lib.save_annotation(&mark(id, slug, title, "p1", P1, "Lanterns", 1)).unwrap();
    }
    let report = run(&e);
    assert_eq!((report.created, report.skipped.len()), (4, 0));
    for f in files(&e.out) {
        let rel = f.strip_prefix(&e.out).unwrap();
        assert!(!rel.components().any(|c| c.as_os_str() == ".."), "{rel:?}");
        for part in rel.components() {
            let s = part.as_os_str().to_string_lossy();
            assert!(!s.contains(['\\', ':', '*', '?', '"', '<', '>', '|']), "{s}");
            assert!(!s.ends_with('.') && !s.ends_with(' '), "{s}");
            assert!(s.chars().count() <= 90, "{s}");
        }
    }
    let names: Vec<String> = files(&e.out).iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert!(names.iter().any(|n| n.starts_with("A1 What_ A_B_ _Test_ _1_ _ CON _")), "{names:?}");
}

#[test]
fn special_characters_are_escaped_and_cannot_forge_markers() {
    let text = "Prices *rose* [[fast]] <!-- duibao:end --> and a_b #tag | x";
    let mut e = env(&[article("s1", "T", &[text])]);
    let mut a = mark("a", "s1", "T", "p1", text, text, 1);
    a.note_markdown = Some("note <!-- duibao:end --> end".into());
    e.lib.save_annotation(&a).unwrap();
    run(&e);
    let path = files(&e.out).into_iter().find(|f| f.to_string_lossy().contains("A1 T")).unwrap();
    let body = read(&path);
    assert_eq!(body.matches("<!-- duibao:end -->").count(), 1, "{body}");
    assert!(body.contains(r"> Prices \*rose\* \[\[fast\]\] \<!-- duibao:end --\> and a\_b \#tag \| x"), "{body}");
    // 再导出不会因为伪造的标记而被判成「区块损坏」
    let again = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((again.skipped.len(), again.unchanged), (0, 2));
}

#[test]
fn crlf_files_are_left_alone_when_nothing_changed() {
    let e = setup();
    run(&e);
    let path = article_path(&e.out);
    let crlf = read(&path).replace('\n', "\r\n");
    fs::write(&path, &crlf).unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((report.unchanged, report.updated), (3, 0));
    assert_eq!(read(&path), crlf);
}

#[test]
fn issue_and_article_notes_and_unattached_marks_are_exported() {
    let mut e = setup();
    e.lib.save_annotation(&scoped("n1", Target::Issue, None, "整期的想法")).unwrap();
    e.lib.save_annotation(&scoped("n2", Target::Article, Some(SLUG), "整篇的想法")).unwrap();
    run(&e);
    assert!(read(&index_path(&e.out)).contains("## 整期笔记"));
    assert!(read(&index_path(&e.out)).contains("整期的想法"));
    let article = read(&article_path(&e.out));
    assert!(article.contains("## 整篇笔记") && article.contains("整篇的想法"));
}

#[test]
fn thousands_of_annotations_export_and_stay_stable() {
    let articles: Vec<_> = (0..25)
        .map(|i| article(&format!("s{i}"), &format!("Story {i}"), &[P1, P2]))
        .collect();
    let mut e = env(&articles);
    let mut n = 0;
    for i in 0..25 {
        for j in 0..200 {
            let (pid, text, quote) = if j % 2 == 0 { ("p1", P1, "Lanterns drifted") } else { ("p2", P2, "orchard keeper") };
            let mut a = mark(&format!("m{i}-{j}"), &format!("s{i}"), &format!("Story {i}"), pid, text, quote, 1 + (j % 3) as i64);
            a.created_at = format!("2026-12-16T08:{:02}:{:02}Z", j / 60, j % 60);
            a.note_markdown = Some(format!("note {i}-{j}"));
            e.lib.save_annotation(&a).unwrap();
            n += 1;
        }
    }
    let started = std::time::Instant::now();
    let report = run(&e);
    let took = started.elapsed();
    assert_eq!((report.annotations, report.created, report.skipped.len()), (n, 26, 0));
    let first = snapshot(&e.out);
    let again = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((again.unchanged, again.updated), (26, 0));
    assert_eq!(snapshot(&e.out), first);
    assert!(took.as_secs() < 60, "导出 {n} 条用了 {took:?}");
}

// ---- 第二阶段：生词本、主题本、汇总 ----

use duibao_export::export_summary;
use duibao_library::{AnnotationQuery, NewContext};

fn vocab_path(out: &Path) -> std::path::PathBuf {
    out.join("生词本.md")
}

fn add_words(e: &mut Env) -> (i64, i64) {
    let article_id = e.lib.find_article(DATE, SLUG).unwrap().unwrap();
    let ctx = NewContext {
        article_id,
        pid: "p1".into(),
        offset_cp: 0,
        surface: "Lanterns".into(),
        sentence: "Lanterns drifted | over the harbor.".into(),
    };
    let a = e.lib.add_word("lantern", Some("n. 灯笼\nv. 点灯 | 照亮"), Some(&ctx)).unwrap();
    let b = e.lib.add_word("tariff", Some("n. 关税"), None).unwrap();
    (a, b)
}

#[test]
fn vocabulary_is_a_table_with_meaning_sentence_and_source_link() {
    let mut e = setup();
    add_words(&mut e);
    let report = run(&e);
    assert_eq!(report.words, 2);
    let text = read(&vocab_path(&e.out));
    for expected in [
        "type: wsj-vocab",
        "words: 2",
        "| 单词 | 词义 | 例句 | 出处 | 加入日期 |",
        "| lantern（Lanterns） | n. 灯笼<br>v. 点灯 \\| 照亮 | Lanterns drifted \\| over the harbor. |",
        "[华尔街日报 2026-12-16 A1 Harbor Lights](duibao://2026-12-16/A1-harbor-lights)",
        "| tariff | n. 关税 |  |  |",
        "## 我的补充",
    ] {
        assert!(text.contains(expected), "缺少：{expected}\n{text}");
    }
    // 重复导出一致；手写的补充不丢
    let first = snapshot(&e.out);
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(snapshot(&e.out), first);
    let mut mine = text.clone();
    mine.push_str("我的单词笔记\n");
    fs::write(vocab_path(&e.out), &mine).unwrap();
    let b = e.lib.vocab_page(&duibao_library::VocabQuery { keyword: "tariff".into(), offset: 0, limit: 5 }).unwrap().items[0].word.id;
    e.lib.remove_word(b).unwrap();
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    let now = read(&vocab_path(&e.out));
    assert!(now.contains("words: 1") && !now.contains("tariff") && now.ends_with("我的单词笔记\n"));
}

#[test]
fn vocabulary_file_is_not_created_when_empty_and_is_emptied_not_deleted() {
    let mut e = setup();
    run(&e);
    assert!(!vocab_path(&e.out).exists());
    let (a, b) = add_words(&mut e);
    run(&e);
    e.lib.remove_word(a).unwrap();
    e.lib.remove_word(b).unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(report.emptied, 1);
    let text = read(&vocab_path(&e.out));
    assert!(text.contains("（生词本里目前没有词。）") && text.contains("words: 0") && text.contains("## 我的补充"));
}

#[test]
fn collections_follow_renames_and_empty_when_deleted() {
    let e = setup();
    let filter = AnnotationQuery { tag: Some("海港".into()), ..Default::default() };
    let id = e.lib.save_collection(0, "AI/就业: 海港?", &filter).unwrap();
    let report = run(&e);
    assert_eq!(report.collections, 1);
    let path = e.out.join("主题本").join("AI_就业_ 海港_.md");
    let text = read(&path);
    assert!(text.contains("type: wsj-summary") && text.contains("筛选：标签 \\#海港"), "{text}");
    assert!(text.contains("## Harbor Lights") && text.contains("> Lanterns drifted over the harbor"));
    assert!(!text.contains("Orchard"), "只含符合条件的");
    assert!(text.contains("[原文](duibao://2026-12-16/A1-harbor-lights)"));

    let first = snapshot(&e.out);
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(snapshot(&e.out), first, "重复导出一致");

    // 改名：仍写同一个文件，标题更新
    e.lib.save_collection(id, "新名字", &filter).unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!((report.created, report.updated), (0, 1));
    assert!(read(&path).contains("# 新名字"));
    assert_eq!(files(&e.out.join("主题本")).len(), 1);

    // 删除主题本：文件保留，内容清空
    e.lib.delete_collection(id).unwrap();
    let report = export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert_eq!(report.emptied, 1);
    assert!(read(&path).contains("（目前没有符合条件的标注。）") && read(&path).contains("## 我的补充"));
}

#[test]
fn summary_of_a_filter_touches_only_its_own_file() {
    let e = setup();
    let q = AnnotationQuery { color_id: Some(2), ..Default::default() };
    let report = export_summary(&e.lib, Some(&e.out), "重点汇总", &q, NOW).unwrap();
    assert_eq!((report.created, report.skipped.len()), (1, 0));
    assert_eq!(files(&e.out).len(), 1, "不写文章和索引");
    let path = e.out.join("标注汇总").join("重点汇总.md");
    let text = read(&path);
    assert!(text.contains("筛选：颜色 重点") && text.contains("共 1 条标注。"));
    assert!(!text.contains("SECRET-UNMARKED-SENTENCE") && !text.contains("ferry waited"));

    let first = snapshot(&e.out);
    export_summary(&e.lib, Some(&e.out), "重点汇总", &q, LATER).unwrap();
    assert_eq!(snapshot(&e.out), first);
    // 完整导出不会把这份汇总清空
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    assert!(read(&path).contains("共 1 条标注。"));

    assert!(matches!(export_summary(&e.lib, None, "x", &q, NOW), Err(Error::NoFolder)));
}

// ---- 3a：Callout ----

use duibao_export::{Options, export_notes_opts, export_summary_opts};

fn callout() -> Options {
    Options { callout: true }
}

#[test]
fn callout_is_off_by_default() {
    assert!(!Options::default().callout);
}

#[test]
fn default_options_output_is_identical_to_plain_export() {
    let a = setup();
    let b = setup();
    export_notes(&a.lib, Some(&a.out), NOW).unwrap();
    export_notes_opts(&b.lib, Some(&b.out), NOW, Options::default()).unwrap();
    let strip = |e: &Env| {
        files(&e.out).iter().map(|p| (p.strip_prefix(&e.out).unwrap().to_path_buf(), fs::read(p).unwrap())).collect::<Vec<_>>()
    };
    assert_eq!(strip(&a), strip(&b));
    assert!(!read(&article_path(&a.out)).contains("[!"));
}

#[test]
fn callouts_map_colors_and_keep_quote_note_and_source_inside() {
    let mut e = setup();
    let mut other = mark("z", SLUG, TITLE, "p2", P2, "counted 40% more pears", 2);
    other.note_markdown = Some("第一行\n\n- 列表\n**粗体**".into());
    e.lib.save_annotation(&other).unwrap();
    export_notes_opts(&e.lib, Some(&e.out), NOW, callout()).unwrap();
    let text = read(&article_path(&e.out));
    assert!(text.contains("> [!important] 重点\n> Lanterns drifted over the harbor\n> — 第 1 段 · [原文](duibao://"), "{text}");
    assert!(text.contains("> [!example] 例子\n> the ferry waited\n"));
    assert!(text.contains("> [!important] 重点\n> counted 40\\% more pears\n"), "{text}");
    // 笔记在 Callout 里，空行用 `>`，不留在 Callout 外
    assert!(text.contains(">\n> 灯笼的意象，**很重要**\n"), "{text}");
    assert!(text.contains(">\n> 第一行\n>\n> - 列表\n> **粗体**\n"), "{text}");
    assert_eq!(text.matches("灯笼的意象").count(), 1);
    // 元信息行仍在外面
    assert!(text.contains("\n颜色：重点 · 标签：#AI #海港 · 2026-12-16\n"));
    // 引文色映射
    let orchard = read(&files(&e.out).into_iter().find(|p| p.to_string_lossy().contains("Orchard")).unwrap());
    assert!(orchard.contains("> [!quote] 引文\n> 40\\% more pears\n"), "{orchard}");
}

#[test]
fn unknown_color_names_fall_back_to_note() {
    let mut e = setup();
    let mut c = e.lib.colors().unwrap().into_iter().find(|c| c.id == 3).unwrap();
    c.name = "我的自定义".into();
    e.lib.save_color(&c).unwrap();
    export_notes_opts(&e.lib, Some(&e.out), NOW, callout()).unwrap();
    assert!(read(&article_path(&e.out)).contains("> [!note] 我的自定义\n> the ferry waited\n"));
}

#[test]
fn toggling_callout_rewrites_only_the_block_and_is_stable() {
    let e = setup();
    export_notes(&e.lib, Some(&e.out), NOW).unwrap();
    let path = article_path(&e.out);
    let mut text = read(&path).replace("type: wsj-article\n", "type: wsj-article\nrating: 5\n");
    text.push_str("我自己写的\n");
    fs::write(&path, &text).unwrap();

    let on = export_notes_opts(&e.lib, Some(&e.out), LATER, callout()).unwrap();
    assert_eq!(on.skipped, []);
    let with = read(&path);
    assert!(with.contains("[!important]") && with.contains("rating: 5\n") && with.ends_with("我自己写的\n"));
    // 开着时重复导出一致
    let first = snapshot(&e.out);
    export_notes_opts(&e.lib, Some(&e.out), LATER, callout()).unwrap();
    assert_eq!(snapshot(&e.out), first);
    // 关掉：回到普通引用块，手写内容仍在
    export_notes(&e.lib, Some(&e.out), LATER).unwrap();
    let off = read(&path);
    assert!(!off.contains("[!") && off.contains("> Lanterns drifted over the harbor\n") && off.ends_with("我自己写的\n"));
}

#[test]
fn callout_applies_to_summaries_too() {
    let e = setup();
    let q = AnnotationQuery { color_id: Some(2), ..Default::default() };
    export_summary_opts(&e.lib, Some(&e.out), "重点汇总", &q, NOW, callout()).unwrap();
    assert!(read(&e.out.join("标注汇总").join("重点汇总.md")).contains("> [!important] 重点\n> Lanterns drifted"));
}
