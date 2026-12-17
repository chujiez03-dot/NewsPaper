//! 书架上的「删除此期」：给对话框的统计，以及删除（可先导出笔记）。
//!
//! 导出和删除在同一个命令里按顺序做：导出失败就停下，什么都不删。

use crate::commands::{library, text};
use crate::export::{callout_on, record_export, saved_folder};
use crate::{AppState, lock};
use duibao_export::Report;
use duibao_library::{IssueFootprint, Library, Removal, parse_time};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, String>;

#[derive(Debug, Serialize)]
pub(crate) struct DeleteInfo {
    #[serde(flatten)]
    footprint: IssueFootprint,
    /// 有划线或笔记（决定要不要出现「先导出」）
    has_marks: bool,
    /// 这一期的划线和笔记自上次导出后没有改动
    exported: bool,
    /// 已设置导出文件夹，且文件夹存在
    export_ready: bool,
    export_folder: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct DeleteResult {
    removal: Removal,
    /// 做了导出时的报告
    exported: Option<Report>,
}

/// 上次导出之后这一期的标注有没有改动。没有标注、没有改动，都算已导出。
/// 时间精确到秒，同一秒内的改动按「还没导出」算，宁可多问一次。
pub(crate) fn already_exported(last_change: Option<&str>, last_export: Option<&str>) -> bool {
    let Some(change) = last_change else {
        return true;
    };
    match (parse_time(change), last_export.and_then(parse_time)) {
        (Some(change), Some(export)) => export > change,
        (None, _) => false,
        (_, None) => false,
    }
}

pub(crate) fn info(lib: &Library, issue_id: i64) -> CmdResult<DeleteInfo> {
    let footprint = lib.issue_footprint(issue_id).map_err(text)?;
    let folder = saved_folder(lib)?;
    let last_export = crate::export::last_export_at(lib)?;
    Ok(DeleteInfo {
        has_marks: footprint.highlights + footprint.notes > 0,
        exported: already_exported(
            footprint.last_annotation_change.as_deref(),
            last_export.as_deref(),
        ),
        export_ready: folder.as_ref().is_some_and(|p| p.is_dir()),
        export_folder: folder.map(|p| p.to_string_lossy().into_owned()),
        footprint,
    })
}

/// `erase`：true = 彻底删除资料库里的副本；false = 移进回收站。
/// `export_first`：先把笔记完整导出一遍，失败就不删。
pub(crate) fn delete(
    lib: &mut Library,
    issue_id: i64,
    erase: bool,
    export_first: bool,
    now: &str,
) -> CmdResult<DeleteResult> {
    // 先确认这一期还在，免得导出了才发现删不了
    lib.issue_footprint(issue_id).map_err(text)?;
    let exported = if export_first {
        let folder = saved_folder(lib)?;
        let opts = duibao_export::Options {
            callout: callout_on(lib)?,
        };
        let report = duibao_export::export_notes_opts(lib, folder.as_deref(), now, opts)
            .map_err(|e| format!("导出失败，没有删除任何内容：{e}"))?;
        record_export(lib, now);
        Some(report)
    } else {
        None
    };
    let removal = lib
        .remove_issue(issue_id, erase)
        .map_err(|e| format!("删除失败：{e}"))?;
    Ok(DeleteResult { removal, exported })
}

#[tauri::command]
pub(crate) async fn issue_delete_info(
    state: State<'_, AppState>,
    issue_id: i64,
) -> CmdResult<DeleteInfo> {
    let lib = library(&state)?;
    info(&lib, issue_id)
}

/// 导出期间持有资料库的锁，并和别的导出排队；放到后台线程，不占界面。
#[tauri::command]
pub(crate) async fn delete_issue(
    app: AppHandle,
    issue_id: i64,
    erase: bool,
    export_first: bool,
) -> CmdResult<DeleteResult> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::export_auto::serialized(|| {
            let state = app.state::<AppState>();
            let mutex = state.library.as_ref().map_err(|e| e.clone())?;
            let mut lib = lock(mutex);
            delete(&mut lib, issue_id, erase, export_first, &crate::export::now()?)
        })
    })
    .await
    .map_err(|e| format!("删除中断：{e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use duibao_contracts::annotation::{Annotation, Color, MarkStyle, Position, Source, Target};

    #[test]
    fn nothing_to_export_counts_as_exported() {
        assert!(already_exported(None, None));
        assert!(already_exported(None, Some("2026-12-01T00:00:00Z")));
    }

    #[test]
    fn exported_only_when_the_export_is_newer_than_the_last_change() {
        let change = Some("2026-12-10T08:00:00Z");
        assert!(!already_exported(change, None), "从没导出过");
        assert!(!already_exported(change, Some("2026-12-09T08:00:00Z")));
        assert!(!already_exported(change, Some("2026-12-10T08:00:00Z")), "同一秒按没导出算");
        assert!(already_exported(change, Some("2026-12-10T08:00:01Z")));
        assert!(!already_exported(Some("不是时间"), Some("2026-12-10T08:00:01Z")));
    }

    // ---- 以下用手工编造的一期，不涉及真实内容 ----

    const PAPER: &str = "示例日报";

    /// 编造的一期：一篇一段的文章，可带一条有笔记的划线。
    fn issue_with_note(note: bool) -> (tempfile::TempDir, Library, i64) {
        use duibao_contracts::article::{Article, Paragraph, ParagraphKind};
        use duibao_contracts::issue::IssueManifest;
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        std::fs::write(dir.path().join("in.pdf"), "假 PDF").unwrap();
        let duibao_library::Stage::New(staging) = lib.stage(&dir.path().join("in.pdf")).unwrap()
        else {
            panic!("不该重复");
        };
        let text = "Lanterns drifted over the harbor.";
        let article = Article {
            schema_version: 1,
            slug: "A1-harbor".into(),
            issue_date: "2030-01-01".into(),
            page_label: "A1".into(),
            section: "Test".into(),
            title: "Harbor Lights".into(),
            subtitle: None,
            authors: Vec::new(),
            regions: Vec::new(),
            paragraphs: vec![Paragraph {
                id: "p1".into(),
                kind: ParagraphKind::Body,
                text: text.into(),
                regions: Vec::new(),
            }],
            figures: Vec::new(),
            word_count: 5,
            confidence: 1.0,
            warnings: Vec::new(),
        };
        let manifest = IssueManifest {
            schema_version: 1,
            paper: PAPER.into(),
            date: "2030-01-01".into(),
            weekend: false,
            volume: None,
            number: None,
            sections: Vec::new(),
            whats_news: Vec::new(),
            pages: Vec::new(),
        };
        let id = lib.commit(staging, &manifest, &[article]).unwrap();
        if note {
            let annotation = Annotation {
                schema_version: 1,
                id: "a".into(),
                target: Target::Range {
                    start: Position { paragraph_id: "p1".into(), offset: 0 },
                    end: Position { paragraph_id: "p1".into(), offset: 8 },
                    quote: text[..8].into(),
                    prefix: String::new(),
                    suffix: text[8..].chars().take(30).collect(),
                    anchored: true,
                },
                color: Some(Color {
                    id: 2,
                    name: "重点".into(),
                    hex: "#f08080".into(),
                    style: MarkStyle::Highlight,
                    hotkey: Some(2),
                }),
                tags: vec![],
                note_markdown: Some("一条笔记".into()),
                source: Source {
                    paper: PAPER.into(),
                    date: "2030-01-01".into(),
                    volume: None,
                    number: None,
                    page_label: Some("A1".into()),
                    section: Some("Test".into()),
                    article_slug: Some("A1-harbor".into()),
                    title: Some("Harbor Lights".into()),
                    subtitle: None,
                    authors: Vec::new(),
                    regions: Vec::new(),
                },
                reading_seconds: 0,
                created_at: "2026-12-16T08:00:00Z".into(),
                updated_at: "2026-12-16T08:00:00Z".into(),
                deleted_at: None,
                permalink: String::new(),
            };
            lib.save_annotation(&annotation).unwrap();
        }
        (dir, lib, id)
    }

    const NOW: &str = "2026-12-17T08:00:00Z";

    #[test]
    fn info_for_an_issue_with_and_without_notes() {
        let (_d, lib, id) = issue_with_note(true);
        let i = info(&lib, id).unwrap();
        assert!(i.has_marks && !i.exported && !i.export_ready);
        assert_eq!((i.footprint.highlights, i.footprint.notes), (1, 1));

        let (_d, lib, id) = issue_with_note(false);
        let i = info(&lib, id).unwrap();
        assert!(!i.has_marks && i.exported);
    }

    #[test]
    fn export_then_remove_marks_the_issue_as_exported_and_trashes_it() {
        let (dir, mut lib, id) = issue_with_note(true);
        let out = dir.path().join("笔记库");
        std::fs::create_dir(&out).unwrap();
        lib.set_setting("export.folder", &serde_json::json!(out.to_string_lossy())).unwrap();

        let r = delete(&mut lib, id, false, true, NOW).unwrap();
        assert_eq!(r.removal, Removal::Trashed);
        assert!(r.exported.is_some());
        assert!(std::fs::read_dir(&out).unwrap().next().is_some(), "笔记确实写出去了");
        assert!(lib.issues().unwrap().is_empty());
        assert!(lib.trash_dir().join("2030-01-01 示例日报/原版.pdf").exists());
    }

    #[test]
    fn export_failure_stops_the_deletion() {
        let (dir, mut lib, id) = issue_with_note(true);
        // 没设文件夹，和文件夹不见了，都要中止
        let err = delete(&mut lib, id, true, true, NOW).unwrap_err();
        assert!(err.contains("导出失败") && err.contains("没有删除"));
        assert_eq!(lib.issues().unwrap().len(), 1);

        let gone = dir.path().join("不存在的文件夹");
        lib.set_setting("export.folder", &serde_json::json!(gone.to_string_lossy())).unwrap();
        assert!(delete(&mut lib, id, true, true, NOW).is_err());
        assert_eq!(lib.issues().unwrap().len(), 1);
        assert!(lib.issue_dir(id).unwrap().join("原版.pdf").exists());
        assert!(!lib.trash_dir().exists() || std::fs::read_dir(lib.trash_dir()).unwrap().next().is_none());
    }

    #[test]
    fn erase_without_export_removes_the_copy_but_keeps_note_text() {
        let (_d, mut lib, id) = issue_with_note(true);
        let folder = lib.issue_dir(id).unwrap();
        let r = delete(&mut lib, id, true, false, NOW).unwrap();
        assert_eq!(r.removal, Removal::Erased);
        assert!(r.exported.is_none());
        assert!(!folder.exists());
        let page = lib.annotation_page(&Default::default()).unwrap();
        assert_eq!(page.total, 1);
        assert!(page.items[0].issue_id.is_none() && page.items[0].article_id.is_none());
    }

    #[test]
    fn an_issue_without_notes_can_be_removed_without_exporting() {
        let (_d, mut lib, id) = issue_with_note(false);
        assert_eq!(delete(&mut lib, id, false, false, NOW).unwrap().removal, Removal::Trashed);
    }

    #[test]
    fn unknown_issue_is_an_error() {
        let (_d, mut lib, id) = issue_with_note(false);
        assert!(delete(&mut lib, id + 9, false, true, NOW).is_err());
    }
}
