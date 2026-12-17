//! 界面调用的命令。全部是 async：不占主线程，导入入库时界面不卡。

use crate::import::{self, ImportOutcome, ImportProgress};
use crate::{AppState, lock};
use duibao_contracts::common::SourceRegion;
use duibao_library::{ArticleRecord, IssueSummary, Library, Progress, Toc};
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::MutexGuard;
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, String>;

/// 阅读器的全部设置项。
const SETTING_KEYS: [&str; 22] = [
    "ui.zoom",
    "ui.theme",
    "ui.day_theme",
    "reader.font_size",
    "reader.last_read_marker",
    "reader.copy_source",
    "reader.copy_always",
    "reader.line_height",
    "reader.para_gap",
    "reader.margin",
    "reader.font",
    "reader.images",
    "ui.theme_mode",
    "ui.night_theme",
    "ui.night_from",
    "ui.night_to",
    "ui.animations",
    "ui.auto_hide_bar",
    "reader.paged",
    "reader.split",
    "reader.toc_open",
    "shelf.open",
];

/// 可以单独给某一期改的项（排版和图片）。
const ISSUE_KEYS: [&str; 6] = [
    "reader.font_size",
    "reader.line_height",
    "reader.para_gap",
    "reader.margin",
    "reader.font",
    "reader.images",
];

#[derive(Serialize)]
pub(crate) struct IssueView {
    #[serde(flatten)]
    issue: IssueSummary,
    /// 头版缩略图的绝对路径
    cover_path: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct TocView {
    toc: Toc,
    /// `toc.pages` 里的路径相对这个目录
    issue_dir: String,
}

#[derive(Serialize)]
pub(crate) struct ArticleView {
    record: ArticleRecord,
    /// 插图路径相对这个目录
    issue_dir: String,
    progress: Option<Progress>,
}

#[derive(Debug, Serialize)]
pub(crate) struct LastRead {
    article_id: i64,
    issue_id: i64,
    title: String,
    date: String,
}

#[derive(Serialize)]
pub(crate) struct ParagraphRegions {
    pid: String,
    regions: Vec<SourceRegion>,
}

/// 一篇文章在原版上占的区域，原版对照里用来高亮和点击跳转。
#[derive(Serialize)]
pub(crate) struct ArticleRegions {
    article_id: i64,
    regions: Vec<SourceRegion>,
    paragraphs: Vec<ParagraphRegions>,
}

#[derive(Debug, Serialize)]
pub(crate) struct BookmarkView {
    id: i64,
    /// 文章所在的期已删除时两个 id 都为 None
    article_id: Option<i64>,
    issue_id: Option<i64>,
    pid: String,
    name: Option<String>,
    date: String,
    page_label: Option<String>,
    title: Option<String>,
    /// 段落开头几个词
    excerpt: String,
}

pub(crate) fn text(e: duibao_library::Error) -> String {
    e.to_string()
}

pub(crate) fn library<'a>(state: &'a State<'_, AppState>) -> CmdResult<MutexGuard<'a, Library>> {
    match &state.library {
        Ok(mutex) => Ok(lock(mutex)),
        Err(reason) => Err(reason.clone()),
    }
}

fn path_string(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

pub(crate) fn settings(lib: &Library) -> CmdResult<Map<String, Value>> {
    let mut out = Map::new();
    for key in SETTING_KEYS {
        if let Some(value) = lib.setting(key).map_err(text)? {
            out.insert(key.to_string(), value);
        }
    }
    Ok(out)
}

pub(crate) fn put_setting(lib: &Library, key: &str, value: &Value) -> CmdResult<()> {
    if !SETTING_KEYS.contains(&key) {
        return Err(format!("未知的设置项：{key}"));
    }
    lib.set_setting(key, value).map_err(text)
}

pub(crate) fn issue_settings(lib: &Library, issue_id: i64) -> CmdResult<Map<String, Value>> {
    let mut out = Map::new();
    for key in ISSUE_KEYS {
        if let Some(value) = lib.issue_setting(issue_id, key).map_err(text)? {
            out.insert(key.to_string(), value);
        }
    }
    Ok(out)
}

/// `value` 为 null 时删掉这一项，回到全局设置。
pub(crate) fn put_issue_setting(
    lib: &Library,
    issue_id: i64,
    key: &str,
    value: &Value,
) -> CmdResult<()> {
    if !ISSUE_KEYS.contains(&key) {
        return Err(format!("不能单期修改的设置项：{key}"));
    }
    lib.set_issue_setting(issue_id, key, value).map_err(text)
}

pub(crate) fn regions_of_issue(lib: &Library, issue_id: i64) -> CmdResult<Vec<ArticleRegions>> {
    let toc = lib.toc(issue_id).map_err(text)?;
    toc.sections
        .iter()
        .flat_map(|s| &s.articles)
        .map(|entry| {
            let article = lib.article(entry.id).map_err(text)?.article;
            Ok(ArticleRegions {
                article_id: entry.id,
                regions: article.regions,
                paragraphs: article
                    .paragraphs
                    .into_iter()
                    .map(|p| ParagraphRegions {
                        pid: p.id,
                        regions: p.regions,
                    })
                    .collect(),
            })
        })
        .collect()
}

/// 书签页按添加时间倒序。
pub(crate) fn bookmark_views(lib: &Library) -> CmdResult<Vec<BookmarkView>> {
    lib.bookmarks()
        .map_err(text)?
        .into_iter()
        .map(|b| {
            let record = match b.article_id {
                Some(id) => Some(lib.article(id).map_err(text)?),
                None => None,
            };
            let excerpt = record
                .as_ref()
                .and_then(|r| r.article.paragraphs.iter().find(|p| p.id == b.pid))
                .map(|p| p.text.chars().take(90).collect())
                .unwrap_or_default();
            Ok(BookmarkView {
                id: b.id,
                article_id: b.article_id,
                issue_id: record.map(|r| r.issue_id),
                pid: b.pid,
                name: b.name,
                date: b.source.date,
                page_label: b.source.page_label,
                title: b.source.title,
                excerpt,
            })
        })
        .collect()
}

pub(crate) fn continue_reading(
    lib: &Library,
    issue_id: Option<i64>,
) -> CmdResult<Option<LastRead>> {
    let Some(progress) = lib.last_read(issue_id).map_err(text)? else {
        return Ok(None);
    };
    let record = lib.article(progress.article_id).map_err(text)?;
    Ok(Some(LastRead {
        article_id: record.id,
        issue_id: record.issue_id,
        title: record.article.title,
        date: record.article.issue_date,
    }))
}

#[tauri::command]
pub(crate) async fn get_settings(state: State<'_, AppState>) -> CmdResult<Map<String, Value>> {
    settings(&*library(&state)?)
}

#[tauri::command]
pub(crate) async fn set_setting(
    state: State<'_, AppState>,
    key: String,
    value: Value,
) -> CmdResult<()> {
    put_setting(&*library(&state)?, &key, &value)
}

#[tauri::command]
pub(crate) async fn list_issues(state: State<'_, AppState>) -> CmdResult<Vec<IssueView>> {
    let lib = library(&state)?;
    let issues = lib.issues().map_err(text)?;
    Ok(issues
        .into_iter()
        .map(|issue| IssueView {
            cover_path: issue
                .cover
                .as_ref()
                .map(|c| path_string(lib.root().join(c))),
            issue,
        })
        .collect())
}

#[tauri::command]
pub(crate) async fn get_toc(state: State<'_, AppState>, issue_id: i64) -> CmdResult<TocView> {
    let lib = library(&state)?;
    Ok(TocView {
        toc: lib.toc(issue_id).map_err(text)?,
        issue_dir: path_string(lib.issue_dir(issue_id).map_err(text)?),
    })
}

#[tauri::command]
pub(crate) async fn get_article(
    state: State<'_, AppState>,
    article_id: i64,
) -> CmdResult<ArticleView> {
    let lib = library(&state)?;
    let record = lib.article(article_id).map_err(text)?;
    Ok(ArticleView {
        issue_dir: path_string(lib.issue_dir(record.issue_id).map_err(text)?),
        progress: lib.progress(article_id).map_err(text)?,
        record,
    })
}

#[tauri::command]
pub(crate) async fn get_issue_settings(
    state: State<'_, AppState>,
    issue_id: i64,
) -> CmdResult<Map<String, Value>> {
    issue_settings(&*library(&state)?, issue_id)
}

#[tauri::command]
pub(crate) async fn set_issue_setting(
    state: State<'_, AppState>,
    issue_id: i64,
    key: String,
    value: Value,
) -> CmdResult<()> {
    put_issue_setting(&*library(&state)?, issue_id, &key, &value)
}

#[tauri::command]
pub(crate) async fn list_bookmarks(state: State<'_, AppState>) -> CmdResult<Vec<BookmarkView>> {
    bookmark_views(&*library(&state)?)
}

#[tauri::command]
pub(crate) async fn add_bookmark(
    state: State<'_, AppState>,
    article_id: i64,
    pid: String,
    name: Option<String>,
) -> CmdResult<i64> {
    let name = name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    library(&state)?
        .add_bookmark(article_id, &pid, name)
        .map_err(text)
}

#[tauri::command]
pub(crate) async fn delete_bookmark(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    library(&state)?.delete_bookmark(id).map_err(text)
}

#[tauri::command]
pub(crate) async fn restore_bookmark(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    library(&state)?.restore_bookmark(id).map_err(text)
}

#[tauri::command]
pub(crate) async fn page_regions(
    state: State<'_, AppState>,
    issue_id: i64,
) -> CmdResult<Vec<ArticleRegions>> {
    regions_of_issue(&*library(&state)?, issue_id)
}

#[tauri::command]
pub(crate) async fn save_progress(
    state: State<'_, AppState>,
    article_id: i64,
    pid: Option<String>,
    fraction: f32,
    finished: bool,
) -> CmdResult<()> {
    library(&state)?
        .save_progress(article_id, pid.as_deref(), fraction, finished)
        .map_err(text)
}

#[tauri::command]
pub(crate) async fn last_read(
    state: State<'_, AppState>,
    issue_id: Option<i64>,
) -> CmdResult<Option<LastRead>> {
    continue_reading(&*library(&state)?, issue_id)
}

/// 依次导入；进度用事件 `import_progress` 发给界面。
#[tauri::command]
pub(crate) async fn import_pdfs(
    app: AppHandle,
    paths: Vec<String>,
) -> CmdResult<Vec<ImportOutcome>> {
    let task = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mutex = match &state.library {
            Ok(mutex) => mutex,
            Err(reason) => return Err(reason.clone()),
        };
        let _one_at_a_time = lock(&state.importing);
        let count = paths.len();
        Ok(paths
            .iter()
            .enumerate()
            .map(|(index, path)| {
                import::import_one(mutex, &state.pdfium_dirs, path.as_ref(), &mut |step| {
                    let event = ImportProgress {
                        file: import::file_name(path.as_ref()),
                        index: index + 1,
                        count,
                        step,
                    };
                    let _ = app.emit("import_progress", event);
                })
            })
            .collect())
    });
    task.await.map_err(|e| format!("导入中断：{e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use duibao_contracts::article::{Article, Paragraph, ParagraphKind};
    use duibao_contracts::issue::IssueManifest;
    use duibao_library::Stage;
    use serde_json::json;

    /// 编造的一期：一篇一段的文章。
    fn issue_with_one_article(dir: &std::path::Path, lib: &mut Library) -> i64 {
        let pdf = dir.join("in.pdf");
        std::fs::write(&pdf, "假 PDF").unwrap();
        let Stage::New(staging) = lib.stage(&pdf).unwrap() else {
            panic!("不该重复");
        };
        let article = Article {
            schema_version: 1,
            slug: "A1-test".into(),
            issue_date: "2030-01-01".into(),
            page_label: "A1".into(),
            section: "Test".into(),
            title: "A Made-Up Title".into(),
            subtitle: None,
            authors: Vec::new(),
            regions: Vec::new(),
            paragraphs: vec![Paragraph {
                id: "p1".into(),
                kind: ParagraphKind::Body,
                text: "A made-up paragraph.".into(),
                regions: Vec::new(),
            }],
            figures: Vec::new(),
            word_count: 3,
            confidence: 1.0,
            warnings: Vec::new(),
        };
        let manifest = IssueManifest {
            schema_version: 1,
            paper: "示例日报".into(),
            date: "2030-01-01".into(),
            weekend: false,
            volume: None,
            number: None,
            sections: Vec::new(),
            whats_news: Vec::new(),
            pages: Vec::new(),
        };
        lib.commit(staging, &manifest, &[article]).unwrap()
    }

    #[test]
    fn issue_settings_override_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let issue = issue_with_one_article(dir.path(), &mut lib);
        put_issue_setting(&lib, issue, "reader.font_size", &json!(28)).unwrap();
        assert_eq!(
            issue_settings(&lib, issue).unwrap()["reader.font_size"],
            json!(28)
        );
        assert!(put_issue_setting(&lib, issue, "ui.zoom", &json!(2)).is_err());
        put_issue_setting(&lib, issue, "reader.font_size", &Value::Null).unwrap();
        assert!(issue_settings(&lib, issue).unwrap().is_empty());
    }

    #[test]
    fn bookmarks_list_delete_restore() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let issue = issue_with_one_article(dir.path(), &mut lib);
        let article = lib.toc(issue).unwrap().sections[0].articles[0].id;
        let id = lib.add_bookmark(article, "p1", Some("记一下")).unwrap();

        let views = bookmark_views(&lib).unwrap();
        assert_eq!(views[0].issue_id, Some(issue));
        assert_eq!(views[0].excerpt, "A made-up paragraph.");
        assert_eq!(views[0].name.as_deref(), Some("记一下"));
        lib.delete_bookmark(id).unwrap();
        assert!(bookmark_views(&lib).unwrap().is_empty());
        lib.restore_bookmark(id).unwrap();

        // 删掉整期后书签还在，只是打不开
        lib.delete_issue(issue).unwrap();
        let views = bookmark_views(&lib).unwrap();
        assert_eq!((views[0].article_id, views[0].issue_id), (None, None));
        assert_eq!(views[0].title.as_deref(), Some("A Made-Up Title"));
    }

    #[test]
    fn settings_round_trip_and_reject_unknown_keys() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path()).unwrap();
        assert!(settings(&lib).unwrap().is_empty());
        put_setting(&lib, "ui.zoom", &json!(1.3)).unwrap();
        assert_eq!(settings(&lib).unwrap()["ui.zoom"], json!(1.3));
        assert!(put_setting(&lib, "ai.key", &json!("x")).is_err());
        assert!(continue_reading(&lib, None).unwrap().is_none());
    }
}
