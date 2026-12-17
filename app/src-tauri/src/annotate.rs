//! M5 标注的命令。读写都走 library 的现有接口。

use crate::AppState;
use crate::commands::{library, text};
use duibao_contracts::annotation::{Annotation, Color, MarkStyle, Target};
use duibao_library::{AnnotationFilter, Library};
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

type CmdResult<T> = Result<T, String>;

#[derive(Debug, Default, Serialize)]
pub(crate) struct ArticleAnnotations {
    own: Vec<Annotation>,
    /// 整篇笔记
    article_notes: Vec<Annotation>,
    /// 整期笔记
    issue_notes: Vec<Annotation>,
    /// 同一期里文章已经对不上号的（重新识别后文章没了或改了名），不能丢掉
    orphans: Vec<Annotation>,
}

/// 永久链接里的文章 slug：现在所属文章的，对不上文章时是创建时的。
fn slug_of(a: &Annotation) -> Option<&str> {
    a.permalink.strip_prefix("duibao://")?.split('/').nth(1)
}

/// 按出处日期取，不按文章 ID：删掉一期再导入后，旧标注没有 ID 可对。
pub(crate) fn of_article(lib: &Library, article_id: i64) -> CmdResult<ArticleAnnotations> {
    let record = lib.article(article_id).map_err(text)?;
    let paper = lib.issue(record.issue_id).map_err(text)?.paper;
    let date = record.article.issue_date;
    let filter = AnnotationFilter {
        date_from: Some(date.clone()),
        date_to: Some(date.clone()),
        ..AnnotationFilter::default()
    };
    let mut out = ArticleAnnotations::default();
    // 同一个 slug 只查一次
    let mut exists: HashMap<String, bool> = HashMap::new();
    for a in lib.annotations(&filter).map_err(text)? {
        if a.source.paper != paper {
            continue;
        }
        if matches!(a.target, Target::Issue) {
            out.issue_notes.push(a);
            continue;
        }
        let slug = slug_of(&a).unwrap_or_default().to_string();
        if slug == record.article.slug {
            match a.target {
                Target::Article => out.article_notes.push(a),
                _ => out.own.push(a),
            }
            continue;
        }
        let found = match exists.get(&slug) {
            Some(&found) => found,
            None => {
                let found = lib.find_article(&date, &slug).map_err(text)?.is_some();
                exists.insert(slug, found);
                found
            }
        };
        if !found {
            out.orphans.push(a);
        }
    }
    Ok(out)
}

/// 名称非空且不超过 12 个字，色值只认 `#rrggbb`（它会进样式表）。
fn checked(mut color: Color) -> CmdResult<Color> {
    color.name = color.name.trim().to_string();
    if color.name.is_empty() || color.name.chars().count() > 12 {
        return Err("颜色名称要 1 到 12 个字".into());
    }
    let hex = color.hex.strip_prefix('#').unwrap_or_default();
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("色值格式不对".into());
    }
    Ok(color)
}

fn put_color(lib: &mut Library, color: Color) -> CmdResult<i64> {
    lib.save_color(&checked(color)?).map_err(text)
}

/// 至少留一种，否则没法划线。
fn drop_color(lib: &Library, id: i64) -> CmdResult<()> {
    let colors = lib.colors().map_err(text)?;
    if colors.len() <= 1 && colors.iter().any(|c| c.id == id) {
        return Err("至少要留一种颜色".into());
    }
    lib.delete_color(id).map_err(text)
}

fn tag_list(lib: &Library) -> CmdResult<Vec<String>> {
    Ok(lib
        .tags()
        .map_err(text)?
        .into_iter()
        .map(|t| t.name)
        .collect())
}

/// 笔记里的链接只放行 http 和 https。
fn web_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// 建库时自带的「好句子」换成「笔记」（写笔记默认用它）。只做一次；用户改过的不动。
fn adopt_note_color(lib: &mut Library) -> CmdResult<()> {
    const DONE: &str = "annotate.note_color";
    if lib.setting(DONE).map_err(text)?.is_some() {
        return Ok(());
    }
    let colors = lib.colors().map_err(text)?;
    let taken = colors.iter().any(|c| c.name == "笔记");
    let old = colors
        .into_iter()
        .find(|c| c.name == "好句子" && c.hex == "#9e9e9e" && c.style == MarkStyle::Wavy);
    if let Some(mut color) = old.filter(|_| !taken) {
        color.name = "笔记".into();
        color.style = MarkStyle::Underline;
        lib.save_color(&color).map_err(text)?;
    }
    lib.set_setting(DONE, &true.into()).map_err(text)
}

#[tauri::command]
pub(crate) async fn save_color(state: State<'_, AppState>, color: Color) -> CmdResult<i64> {
    crate::export_auto::notify_changed();
    put_color(&mut *library(&state)?, color)
}

#[tauri::command]
pub(crate) async fn delete_color(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    crate::export_auto::notify_changed();
    drop_color(&*library(&state)?, id)
}

#[tauri::command]
pub(crate) async fn list_tags(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    tag_list(&*library(&state)?)
}

/// 用系统浏览器打开。插件只在这里调用，不向界面开放它的权限。
#[tauri::command]
pub(crate) async fn open_link(url: String) -> CmdResult<()> {
    if !web_link(&url) {
        return Err("只能打开 http 或 https 链接".into());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| format!("打不开链接：{e}"))
}

#[tauri::command]
pub(crate) async fn list_colors(state: State<'_, AppState>) -> CmdResult<Vec<Color>> {
    let mut lib = library(&state)?;
    adopt_note_color(&mut lib)?;
    lib.colors().map_err(text)
}

#[tauri::command]
pub(crate) async fn article_annotations(
    state: State<'_, AppState>,
    article_id: i64,
) -> CmdResult<ArticleAnnotations> {
    of_article(&*library(&state)?, article_id)
}

#[tauri::command]
pub(crate) async fn save_annotation(
    state: State<'_, AppState>,
    annotation: Annotation,
) -> CmdResult<()> {
    crate::export_auto::notify_changed();
    library(&state)?.save_annotation(&annotation).map_err(text)
}

#[tauri::command]
pub(crate) async fn delete_annotation(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    crate::export_auto::notify_changed();
    library(&state)?.delete_annotation(&id).map_err(text)
}

#[tauri::command]
pub(crate) async fn restore_annotation(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    crate::export_auto::notify_changed();
    library(&state)?.restore_annotation(&id).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use duibao_contracts::annotation::Position;
    use duibao_contracts::article::{Article, Paragraph, ParagraphKind};
    use duibao_contracts::issue::IssueManifest;
    use duibao_library::Stage;

    const DATE: &str = "2030-01-01";
    // 编造的文字，带 UTF-16 里占两个单元的字符
    const TEXT: &str = "Tide 🌊 tables measured 𝔸 and 𠮷 today.";

    fn article(slug: &str, title: &str) -> Article {
        Article {
            schema_version: 1,
            slug: slug.into(),
            issue_date: DATE.into(),
            page_label: "A1".into(),
            section: "Test".into(),
            title: title.into(),
            subtitle: None,
            authors: Vec::new(),
            regions: Vec::new(),
            paragraphs: vec![Paragraph {
                id: "p1".into(),
                kind: ParagraphKind::Body,
                text: TEXT.into(),
                regions: Vec::new(),
            }],
            figures: Vec::new(),
            word_count: 6,
            confidence: 1.0,
            warnings: Vec::new(),
        }
    }

    /// 返回 (期, 第一篇, 第二篇)
    fn two_articles(dir: &std::path::Path, lib: &mut Library) -> (i64, i64, i64) {
        let pdf = dir.join("in.pdf");
        std::fs::write(&pdf, "假 PDF").unwrap();
        let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
            panic!("不该重复");
        };
        let manifest = IssueManifest {
            schema_version: 1,
            paper: "示例日报".into(),
            date: DATE.into(),
            weekend: false,
            volume: None,
            number: None,
            sections: Vec::new(),
            whats_news: Vec::new(),
            pages: Vec::new(),
        };
        let articles = [
            article("A1-first", "First Made-Up Title"),
            article("A1-second", "Second Made-Up Title"),
        ];
        let issue = lib.commit(staging, &manifest, &articles).unwrap();
        let find = |slug| lib.find_article(DATE, slug).unwrap().unwrap();
        (issue, find("A1-first"), find("A1-second"))
    }

    /// 按界面发来的 JSON 构造，顺便盯住字段名。
    fn mark(id: &str, slug: &str) -> Annotation {
        serde_json::from_value(serde_json::json!({
            "schema_version": 1, "id": id,
            "target": {
                "scope": "range",
                "start": { "paragraph_id": "p1", "offset": 5 },
                "end": { "paragraph_id": "p1", "offset": 6 },
                "quote": "🌊", "prefix": "Tide ", "suffix": " tables", "anchored": true
            },
            "color": { "id": 1, "name": "引文", "hex": "#7cc576", "style": "highlight", "hotkey": 1 },
            "tags": [], "note_markdown": null,
            "source": {
                "paper": "示例日报", "date": DATE, "volume": null, "number": null,
                "page_label": "A1", "section": "Test", "article_slug": slug,
                "title": "Made Up", "subtitle": null, "authors": [], "regions": []
            },
            "reading_seconds": 0,
            "created_at": "2030-01-01T00:00:00.000Z",
            "updated_at": "2030-01-01T00:00:00.000Z",
            "deleted_at": null, "permalink": ""
        }))
        .unwrap()
    }

    fn ids(list: &[Annotation]) -> Vec<&str> {
        list.iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn each_article_gets_its_own_and_the_homeless_ones() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let (_, first, second) = two_articles(dir.path(), &mut lib);
        lib.save_annotation(&mark("a", "A1-first")).unwrap();
        lib.save_annotation(&mark("b", "A1-second")).unwrap();
        lib.save_annotation(&mark("c", "A1-gone")).unwrap();
        let mut lost = mark("d", "A1-first");
        if let Target::Range { anchored, .. } = &mut lost.target {
            *anchored = false;
        }
        lib.save_annotation(&lost).unwrap();

        let one = of_article(&lib, first).unwrap();
        assert_eq!(ids(&one.own), ["a", "d"]);
        assert_eq!(ids(&one.orphans), ["c"]);
        assert_eq!(ids(&of_article(&lib, second).unwrap().own), ["b"]);
        // 偏移按码点原样存取
        let Target::Range { start, end, .. } = &one.own[0].target else {
            panic!("应该是划线");
        };
        assert_eq!((start.offset, end.offset), (5, 6));
        assert_eq!(
            start,
            &Position {
                paragraph_id: "p1".into(),
                offset: TEXT.chars().position(|c| c == '🌊').unwrap() as u32,
            }
        );
    }

    fn note(id: &str, scope: &str, slug: Option<&str>, tags: &[&str]) -> Annotation {
        let mut value = serde_json::to_value(mark(id, "x")).unwrap();
        value["target"] = serde_json::json!({ "scope": scope });
        value["color"] = serde_json::Value::Null;
        value["note_markdown"] = "**made up** note".into();
        value["tags"] = serde_json::json!(tags);
        value["source"]["article_slug"] = serde_json::json!(slug);
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn article_and_issue_notes_with_tags() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let (issue, first, second) = two_articles(dir.path(), &mut lib);
        lib.save_annotation(&note("n", "article", Some("A1-first"), &["潮汐", "Tide"]))
            .unwrap();
        lib.save_annotation(&note("w", "issue", None, &[])).unwrap();
        lib.save_annotation(&note("o", "article", Some("A1-gone"), &[]))
            .unwrap();

        let one = of_article(&lib, first).unwrap();
        assert_eq!(ids(&one.article_notes), ["n"]);
        assert_eq!(ids(&one.issue_notes), ["w"]);
        assert_eq!(ids(&one.orphans), ["o"]);
        assert!(one.own.is_empty());
        assert_eq!(one.article_notes[0].tags, ["Tide", "潮汐"]);
        assert_eq!(tag_list(&lib).unwrap(), ["Tide", "潮汐"]);
        let two = of_article(&lib, second).unwrap();
        assert!(two.article_notes.is_empty());
        assert_eq!(ids(&two.issue_notes), ["w"]);

        lib.delete_issue(issue).unwrap();
        let (_, again, _) = two_articles(dir.path(), &mut lib);
        let back = of_article(&lib, again).unwrap();
        assert_eq!(ids(&back.article_notes), ["n"]);
        assert_eq!(ids(&back.issue_notes), ["w"]);
    }

    #[test]
    fn colors_are_checked_and_limited() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let new = |name: &str, hex: &str| {
            serde_json::from_value::<Color>(serde_json::json!({
                "id": 0, "name": name, "hex": hex, "style": "wavy", "hotkey": 1
            }))
            .unwrap()
        };
        assert!(put_color(&mut lib, new("  ", "#112233")).is_err());
        assert!(put_color(&mut lib, new("甲", "red;x:y")).is_err());
        let id = put_color(&mut lib, new(" 甲 ", "#112233")).unwrap();
        let colors = lib.colors().unwrap();
        let added = colors.iter().find(|c| c.id == id).unwrap();
        assert_eq!((added.name.as_str(), added.hotkey), ("甲", Some(1)));
        // 快捷键从原来的颜色上挪走了
        assert_eq!(colors.iter().filter(|c| c.hotkey == Some(1)).count(), 1);
        put_color(&mut lib, new("乙", "#112233")).unwrap();
        put_color(&mut lib, new("丙", "#112233")).unwrap();
        assert!(put_color(&mut lib, new("丁", "#112233")).is_err());

        let all = lib.colors().unwrap();
        for c in &all[1..] {
            drop_color(&lib, c.id).unwrap();
        }
        assert!(drop_color(&lib, all[0].id).is_err());
    }

    #[test]
    fn note_color_replaces_the_default_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        adopt_note_color(&mut lib).unwrap();
        let mut colors = lib.colors().unwrap();
        assert!(colors.iter().all(|c| c.name != "好句子"));
        let mut note = colors.pop().unwrap();
        assert_eq!((note.name.as_str(), note.hotkey), ("笔记", Some(6)));
        assert_eq!(note.style, MarkStyle::Underline);
        // 之后用户改回原样，不再动它
        note.name = "好句子".into();
        note.style = MarkStyle::Wavy;
        lib.save_color(&note).unwrap();
        adopt_note_color(&mut lib).unwrap();
        assert!(lib.colors().unwrap().iter().any(|c| c.name == "好句子"));
    }

    #[test]
    fn only_web_links_open() {
        assert!(web_link("https://example.com/a?b=1&c=2"));
        assert!(web_link("HTTP://example.com"));
        for bad in [
            "file:///C:/Windows",
            "javascript:alert(1)",
            "example.com",
            "https://a b",
            " https://example.com",
        ] {
            assert!(!web_link(bad), "{bad}");
        }
    }

    #[test]
    fn delete_restore_and_reimported_issue() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let (issue, first, _) = two_articles(dir.path(), &mut lib);
        lib.save_annotation(&mark("a", "A1-first")).unwrap();
        lib.delete_annotation("a").unwrap();
        assert!(of_article(&lib, first).unwrap().own.is_empty());
        lib.restore_annotation("a").unwrap();
        assert_eq!(ids(&of_article(&lib, first).unwrap().own), ["a"]);

        lib.delete_issue(issue).unwrap();
        let (_, again, _) = two_articles(dir.path(), &mut lib);
        assert_eq!(ids(&of_article(&lib, again).unwrap().own), ["a"]);
    }
}
