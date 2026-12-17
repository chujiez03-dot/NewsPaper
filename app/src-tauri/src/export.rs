//! M7 导出的命令。文件夹保存在资料库的设置里（键 `export.folder`），默认为空；没设置就什么都不写。

use crate::commands::{library, text};
use crate::{AppState, lock};
use duibao_export::Report;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, String>;

const KEY: &str = "export.folder";

#[derive(Serialize)]
pub(crate) struct ExportStatus {
    /// 用户选的文件夹，没选是 None
    folder: Option<String>,
    /// 能导出吗
    ready: bool,
    /// 不能导出时给界面看的原因
    hint: Option<String>,
}

fn saved_folder(lib: &duibao_library::Library) -> CmdResult<Option<PathBuf>> {
    Ok(lib
        .setting(KEY)
        .map_err(text)?
        .and_then(|v| v.as_str().map(PathBuf::from))
        .filter(|p| !p.as_os_str().is_empty()))
}

fn status_of(folder: Option<PathBuf>) -> ExportStatus {
    let (ready, hint) = match &folder {
        None => (false, Some("请先在设置里选择导出文件夹".to_string())),
        Some(p) if !p.is_dir() => (false, Some("导出文件夹找不到了，请重新选择".to_string())),
        Some(_) => (true, None),
    };
    ExportStatus {
        folder: folder.map(|p| p.to_string_lossy().into_owned()),
        ready,
        hint,
    }
}

#[tauri::command]
pub(crate) async fn export_status(state: State<'_, AppState>) -> CmdResult<ExportStatus> {
    Ok(status_of(saved_folder(&*library(&state)?)?))
}

/// `None` 或空字符串 = 清除设置。
#[tauri::command]
pub(crate) async fn set_export_folder(
    state: State<'_, AppState>,
    path: Option<String>,
) -> CmdResult<ExportStatus> {
    let lib = library(&state)?;
    match path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty()) {
        Some(p) => {
            if !PathBuf::from(&p).is_dir() {
                return Err("这个文件夹不存在".into());
            }
            lib.set_setting(KEY, &serde_json::Value::String(p)).map_err(text)?;
        }
        None => lib.set_setting(KEY, &serde_json::Value::Null).map_err(text)?,
    }
    Ok(status_of(saved_folder(&lib)?))
}

/// 把汇总页当前的筛选结果导出成一篇 Markdown（`标注汇总/<名字>.md`）。
#[tauri::command]
pub(crate) async fn export_summary(
    app: AppHandle,
    name: String,
    query: duibao_library::AnnotationQuery,
) -> CmdResult<Report> {
    if name.trim().is_empty() || name.chars().count() > 40 {
        return Err("名字要 1 到 40 个字".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mutex = state.library.as_ref().map_err(|e| e.clone())?;
        let lib = lock(mutex);
        let folder = saved_folder(&lib)?;
        let now = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|e| e.to_string())?;
        duibao_export::export_summary(&lib, folder.as_deref(), &name, &query, &now)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 导出期间持有资料库的锁，其他读写会等一下；导出放到后台线程，不占界面。
#[tauri::command]
pub(crate) async fn export_obsidian(app: AppHandle) -> CmdResult<Report> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mutex = state.library.as_ref().map_err(|e| e.clone())?;
        let lib = lock(mutex);
        let folder = saved_folder(&lib)?;
        let now = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|e| e.to_string())?;
        duibao_export::export_notes(&lib, folder.as_deref(), &now).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_selected_means_not_ready_with_the_agreed_hint() {
        let s = status_of(None);
        assert!(!s.ready);
        assert_eq!(s.hint.as_deref(), Some("请先在设置里选择导出文件夹"));
    }

    #[test]
    fn a_missing_folder_is_not_ready() {
        let s = status_of(Some(PathBuf::from("Z:/这里没有/文件夹")));
        assert!(!s.ready && s.hint.is_some());
    }

    #[test]
    fn existing_folder_is_ready() {
        let dir = tempfile::tempdir().unwrap();
        assert!(status_of(Some(dir.path().to_path_buf())).ready);
    }
}
