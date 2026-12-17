//! M5 标注汇总页和主题本的命令。删除和恢复用 annotate.rs 里已有的。

use crate::AppState;
use crate::commands::{library, text};
use duibao_library::{AnnotationFacets, AnnotationPage, AnnotationQuery, Collection, Library};
use tauri::State;

type CmdResult<T> = Result<T, String>;

/// 名字非空且不超过 20 个字。
fn put_collection(lib: &Library, id: i64, name: &str, filter: &AnnotationQuery) -> CmdResult<i64> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 20 {
        return Err("主题本名字要 1 到 20 个字".into());
    }
    lib.save_collection(id, name, filter).map_err(text)
}

#[tauri::command]
pub(crate) async fn annotation_page(
    state: State<'_, AppState>,
    query: AnnotationQuery,
) -> CmdResult<AnnotationPage> {
    library(&state)?.annotation_page(&query).map_err(text)
}

#[tauri::command]
pub(crate) async fn annotation_facets(state: State<'_, AppState>) -> CmdResult<AnnotationFacets> {
    library(&state)?.annotation_facets().map_err(text)
}

#[tauri::command]
pub(crate) async fn list_collections(state: State<'_, AppState>) -> CmdResult<Vec<Collection>> {
    library(&state)?.collections().map_err(text)
}

#[tauri::command]
pub(crate) async fn save_collection(
    state: State<'_, AppState>,
    id: i64,
    name: String,
    filter: AnnotationQuery,
) -> CmdResult<i64> {
    crate::export_auto::notify_changed();
    put_collection(&*library(&state)?, id, &name, &filter)
}

#[tauri::command]
pub(crate) async fn delete_collection(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    crate::export_auto::notify_changed();
    library(&state)?.delete_collection(id).map_err(text)
}

#[tauri::command]
pub(crate) async fn tag_annotations(
    state: State<'_, AppState>,
    ids: Vec<String>,
    tag: String,
    add: bool,
) -> CmdResult<usize> {
    crate::export_auto::notify_changed();
    library(&state)?
        .tag_annotations(&ids, &tag, add)
        .map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 按界面发来的 JSON 构造，盯住字段名。
    #[test]
    fn query_and_collection_from_the_interface() {
        let query: AnnotationQuery = serde_json::from_value(serde_json::json!({
            "color_id": 2, "tag": "潮汐", "paper": "示例日报", "date": "2030-01-01",
            "slug": "A1-first", "keyword": "tide", "deleted": true, "unanchored": true,
            "offset": 50, "limit": 50
        }))
        .unwrap();
        assert_eq!(
            (
                query.color_id,
                query.offset,
                query.deleted,
                query.unanchored
            ),
            (Some(2), 50, true, true)
        );

        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path().join("库")).unwrap();
        assert!(put_collection(&lib, 0, " ", &query).is_err());
        assert!(put_collection(&lib, 0, &"长".repeat(21), &query).is_err());
        put_collection(&lib, 0, "潮汐", &query).unwrap();
        let sent = serde_json::to_value(lib.collections().unwrap()).unwrap();
        assert_eq!(sent[0]["filter"]["tag"], "潮汐");
        assert_eq!(sent[0]["filter"]["deleted"], false);
        let page = serde_json::to_value(lib.annotation_page(&query).unwrap()).unwrap();
        assert_eq!(page, serde_json::json!({ "total": 0, "items": [] }));
    }
}
