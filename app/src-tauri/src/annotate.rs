//! M5 标注的命令。读写都走 library 的现有接口。

use crate::AppState;
use crate::commands::{library, text};
use duibao_contracts::annotation::{Annotation, Color, Target};
use duibao_library::{AnnotationFilter, Library};
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

type CmdResult<T> = Result<T, String>;

#[derive(Debug, Default, Serialize)]
pub(crate) struct ArticleAnnotations {
    own: Vec<Annotation>,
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
        if a.source.paper != paper || !matches!(a.target, Target::Range { .. }) {
            continue;
        }
        let slug = slug_of(&a).unwrap_or_default().to_string();
        if slug == record.article.slug {
            out.own.push(a);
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

#[tauri::command]
pub(crate) async fn list_colors(state: State<'_, AppState>) -> CmdResult<Vec<Color>> {
    library(&state)?.colors().map_err(text)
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
    library(&state)?.save_annotation(&annotation).map_err(text)
}

#[tauri::command]
pub(crate) async fn delete_annotation(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    library(&state)?.delete_annotation(&id).map_err(text)
}

#[tauri::command]
pub(crate) async fn restore_annotation(state: State<'_, AppState>, id: String) -> CmdResult<()> {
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
