//! M7 导出的命令。文件夹保存在资料库的设置里（键 `export.folder`），默认为空；没设置就什么都不写。

use crate::commands::{library, text};
use crate::{AppState, lock};
use duibao_export::Report;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, String>;

const KEY: &str = "export.folder";

const CALLOUT_KEY: &str = "export.callout";
/// 最近一次成功完整导出的开始时间（RFC 3339），删除一期前用来判断笔记是否已导出。
const LAST_KEY: &str = "export.last_at";

pub(crate) fn last_export_at(lib: &duibao_library::Library) -> CmdResult<Option<String>> {
    Ok(lib
        .setting(LAST_KEY)
        .map_err(text)?
        .and_then(|v| v.as_str().map(str::to_string)))
}

/// 记下一次成功的导出。记不上不影响导出本身，只是之后会多问一次。
pub(crate) fn record_export(lib: &duibao_library::Library, at: &str) {
    let _ = lib.set_setting(LAST_KEY, &serde_json::Value::String(at.to_string()));
}

/// 默认关：没设置过就是 false。
pub(crate) fn callout_on(lib: &duibao_library::Library) -> CmdResult<bool> {
    Ok(lib
        .setting(CALLOUT_KEY)
        .map_err(text)?
        .and_then(|v| v.as_bool())
        .unwrap_or(false))
}

#[tauri::command]
pub(crate) async fn set_export_callout(state: State<'_, AppState>, on: bool) -> CmdResult<ExportStatus> {
    let lib = library(&state)?;
    lib.set_setting(CALLOUT_KEY, &serde_json::Value::Bool(on)).map_err(text)?;
    current_status(&lib)
}

#[derive(Serialize)]
pub(crate) struct ExportStatus {
    /// 用户选的文件夹，没选是 None
    folder: Option<String>,
    /// 标注变化 10 秒后自动导出（默认 false）
    auto: bool,
    /// 最近一次自动导出的结果
    last_auto: Option<crate::export_auto::AutoResult>,
    /// 用 Callout 语法显示划线（默认 false）
    callout: bool,
    /// 能导出吗
    ready: bool,
    /// 不能导出时给界面看的原因
    hint: Option<String>,
}

fn current_status(lib: &duibao_library::Library) -> CmdResult<ExportStatus> {
    let mut s = status_of(saved_folder(lib)?, callout_on(lib)?);
    s.auto = crate::export_auto::auto_on(lib)?;
    s.last_auto = crate::export_auto::last_result();
    Ok(s)
}

pub(crate) fn saved_folder(lib: &duibao_library::Library) -> CmdResult<Option<PathBuf>> {
    Ok(lib
        .setting(KEY)
        .map_err(text)?
        .and_then(|v| v.as_str().map(PathBuf::from))
        .filter(|p| !p.as_os_str().is_empty()))
}

fn status_of(folder: Option<PathBuf>, callout: bool) -> ExportStatus {
    let (ready, hint) = match &folder {
        None => (false, Some("请先在设置里选择导出文件夹".to_string())),
        Some(p) if !p.is_dir() => (false, Some("导出文件夹不存在，请重新选择".to_string())),
        Some(_) => (true, None),
    };
    ExportStatus {
        callout,
        auto: false,
        last_auto: None,
        folder: folder.map(|p| p.to_string_lossy().into_owned()),
        ready,
        hint,
    }
}

#[tauri::command]
pub(crate) async fn export_status(state: State<'_, AppState>) -> CmdResult<ExportStatus> {
    let lib = library(&state)?;
    current_status(&lib)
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
    current_status(&lib)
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
        // 和别的导出排队，不并行
        crate::export_auto::serialized(|| {
            let state = app.state::<AppState>();
            let mutex = state.library.as_ref().map_err(|e| e.clone())?;
            let lib = lock(mutex);
            let folder = saved_folder(&lib)?;
            let opts = duibao_export::Options { callout: callout_on(&lib)? };
            duibao_export::export_summary_opts(&lib, folder.as_deref(), &name, &query, &now()?, opts)
                .map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn now() -> CmdResult<String> {
    time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .map_err(|e| e.to_string())?
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|e| e.to_string())
}

/// 完整导出（手动和自动更新共用）。持有资料库的锁，并和别的导出排队。
pub(crate) fn export_everything(app: &AppHandle) -> CmdResult<Report> {
    crate::export_auto::serialized(|| {
        let state = app.state::<AppState>();
        let mutex = state.library.as_ref().map_err(|e| e.clone())?;
        let lib = lock(mutex);
        let folder = saved_folder(&lib)?;
        let opts = duibao_export::Options { callout: callout_on(&lib)? };
        let at = now()?;
        let report = duibao_export::export_notes_opts(&lib, folder.as_deref(), &at, opts)
            .map_err(|e| e.to_string())?;
        record_export(&lib, &at);
        Ok(report)
    })
}

/// 导出期间持有资料库的锁，其他读写会等一下；导出放到后台线程，不占界面。
#[tauri::command]
pub(crate) async fn export_obsidian(app: AppHandle) -> CmdResult<Report> {
    tauri::async_runtime::spawn_blocking(move || export_everything(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_selected_means_not_ready_with_the_agreed_hint() {
        let s = status_of(None, false);
        assert!(!s.ready);
        assert_eq!(s.hint.as_deref(), Some("请先在设置里选择导出文件夹"));
    }

    #[test]
    fn a_missing_folder_is_not_ready() {
        let s = status_of(Some(PathBuf::from("Z:/这里没有/文件夹")), false);
        assert!(!s.ready && s.hint.is_some());
    }

    #[test]
    fn existing_folder_is_ready() {
        let dir = tempfile::tempdir().unwrap();
        assert!(status_of(Some(dir.path().to_path_buf()), false).ready);
    }

    #[test]
    fn callout_is_off_until_the_user_turns_it_on() {
        let dir = tempfile::tempdir().unwrap();
        let lib = duibao_library::Library::open(dir.path().join("库")).unwrap();
        assert_eq!(lib.setting(CALLOUT_KEY).unwrap(), None, "没有预置值");
        assert!(!callout_on(&lib).unwrap());
        assert!(!status_of(None, callout_on(&lib).unwrap()).callout);
        lib.set_setting(CALLOUT_KEY, &serde_json::Value::Bool(true)).unwrap();
        assert!(callout_on(&lib).unwrap());
        lib.set_setting(CALLOUT_KEY, &serde_json::Value::Null).unwrap();
        assert!(!callout_on(&lib).unwrap());
    }

    #[test]
    fn a_garbled_setting_still_means_off() {
        let dir = tempfile::tempdir().unwrap();
        let lib = duibao_library::Library::open(dir.path().join("库")).unwrap();
        lib.set_setting(CALLOUT_KEY, &serde_json::json!("yes")).unwrap();
        assert!(!callout_on(&lib).unwrap());
    }
}
