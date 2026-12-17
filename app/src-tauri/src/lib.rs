//! 只做接线：把各模块接到界面。

mod about;
mod annotate;
mod commands;
mod delete;
mod export;
mod export_auto;
mod import;
mod learn;
mod maintenance;
mod overview;
mod region;

use duibao_learn::{AiClient, Dictionary, NoAi};
use duibao_library::Library;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{App, Manager};

/// 资料库里放报纸文件的子目录；界面只能读到这里面的文件。
const ASSET_SUBDIR: &str = "报纸";

pub(crate) struct AppState {
    /// 打开失败时保存原因，由命令报给界面，不让程序崩溃。
    pub library: Result<Mutex<Library>, String>,
    /// 同一时间只跑一个导入，控制内存。
    pub importing: Mutex<()>,
    pub pdfium_dirs: Vec<PathBuf>,
    /// 第一次查词时才打开
    pub dictionary: Dictionary,
    /// AI 服务。M8 做好之前是 NoAi：什么都不发。
    pub ai: Arc<dyn AiClient>,
}

/// 持锁期间出过 panic 也继续用：数据库事务已经自己回滚。
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// 开发和测试时可以用环境变量换目录；发布版不认。
fn dev_override(name: &str) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        std::env::var_os(name).map(PathBuf::from)
    } else {
        None
    }
}

/// pdfium.dll 的查找位置。
fn pdfium_dirs(app: &App) -> Vec<PathBuf> {
    if let Some(dir) = dev_override("DUIBAO_PDFIUM_DIR") {
        return vec![dir];
    }
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.to_path_buf());
    }
    if let Ok(dir) = app.path().resource_dir() {
        dirs.push(dir);
    }
    if cfg!(debug_assertions) {
        dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/importer/pdfium"));
    }
    dirs
}

/// 词典库的位置。开发时用 fetch-ecdict.ps1 生成的那份；发布版由 M9 打进资源目录。
fn dictionary_path(app: &App) -> PathBuf {
    if let Some(path) = dev_override("DUIBAO_DICT") {
        return path;
    }
    if cfg!(debug_assertions) {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/learn/data/ecdict.db");
    }
    app.path()
        .resource_dir()
        .unwrap_or_default()
        .join("ecdict.db")
}

fn open_library(app: &App) -> Result<Library, String> {
    let root = match dev_override("DUIBAO_LIBRARY") {
        Some(root) => root,
        None => app
            .path()
            .document_dir()
            .map_err(|e| format!("找不到「文档」文件夹：{e}"))?
            .join("读报资料库"),
    };
    let library = Library::open(&root).map_err(|e| format!("打不开资料库：{e}"))?;
    let assets = root.join(ASSET_SUBDIR);
    std::fs::create_dir_all(&assets).map_err(|e| format!("打不开资料库：{e}"))?;
    app.asset_protocol_scope()
        .allow_directory(&assets, true)
        .map_err(|e| format!("无法读取资料库图片：{e}"))?;
    Ok(library)
}

pub fn run() {
    tauri::Builder::default()
        // 必须最先注册：同一资料库只能开一个实例
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(AppState {
                library: open_library(app).map(Mutex::new),
                importing: Mutex::new(()),
                pdfium_dirs: pdfium_dirs(app),
                dictionary: Dictionary::new(dictionary_path(app)),
                ai: Arc::new(NoAi),
            });
            export_auto::init(app.handle());
            maintenance::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            about::about_info,
            about::read_license,
            commands::get_settings,
            commands::set_setting,
            commands::list_issues,
            commands::get_toc,
            commands::get_article,
            commands::page_regions,
            region::extract_region_text,
            commands::list_bookmarks,
            commands::get_issue_settings,
            commands::set_issue_setting,
            commands::add_bookmark,
            commands::delete_bookmark,
            commands::restore_bookmark,
            commands::save_progress,
            commands::last_read,
            commands::import_pdfs,
            delete::issue_delete_info,
            delete::delete_issue,
            annotate::list_colors,
            annotate::article_annotations,
            annotate::save_annotation,
            annotate::delete_annotation,
            annotate::restore_annotation,
            annotate::save_color,
            annotate::delete_color,
            annotate::list_tags,
            annotate::open_link,
            overview::annotation_page,
            overview::annotation_facets,
            overview::list_collections,
            overview::save_collection,
            overview::delete_collection,
            overview::tag_annotations,
            export::export_status,
            export::set_export_folder,
            export::export_obsidian,
            export::export_summary,
            export::set_export_callout,
            export_auto::set_export_auto,
            learn::lookup_word,
            learn::add_word,
            learn::remove_word,
            learn::restore_word,
            learn::vocab_page,
            learn::vocab_contexts,
            learn::due_words,
            learn::review_word,
            learn::split_text,
            learn::ai_status,
            learn::translate_selection,
            learn::explain_sentence,
            learn::cancel_ai,
        ])
        .run(tauri::generate_context!())
        .expect("启动读报失败");
}
