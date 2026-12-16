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
const SETTING_KEYS: [&str; 5] = [
    "ui.zoom",
    "ui.theme",
    "ui.day_theme",
    "reader.font_size",
    "reader.last_read_marker",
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

fn text(e: duibao_library::Error) -> String {
    e.to_string()
}

fn library<'a>(state: &'a State<'_, AppState>) -> CmdResult<MutexGuard<'a, Library>> {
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
    use serde_json::json;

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
