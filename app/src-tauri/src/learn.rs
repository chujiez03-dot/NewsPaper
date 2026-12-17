//! M6 查词和生词本的命令：词典和间隔计算在 crates/learn，读写在 library。

use crate::AppState;
use crate::commands::{library, text, text as text_of};
use duibao_learn::{Dictionary, Grade, Lookup, Outcome, Purpose, RuleSplitter, Segment};
use duibao_library::{
    Library, NewContext, VocabContext, VocabItem, VocabPage, VocabQuery, VocabSchedule, VocabWord,
};
use serde::{Deserialize, Serialize};
use tauri::State;

type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
pub(crate) struct LookupView {
    /// 词典没装时为 false，仍可以手工加入生词本
    installed: bool,
    lookup: Option<Lookup>,
    /// 这个词的查词次数和是否已在生词本
    word: Option<VocabWord>,
}

#[derive(Deserialize)]
pub(crate) struct NewWord {
    article_id: i64,
    pid: String,
    /// 按码点计
    offset: u32,
    surface: String,
    lemma: String,
    meaning: Option<String>,
}

fn lookup(dict: &Dictionary, word: &str) -> CmdResult<Option<Lookup>> {
    dict.lookup(word).map_err(|e| e.to_string())
}

/// 原句由这里从段落里取，界面只报位置。
fn add(lib: &mut Library, new: NewWord) -> CmdResult<i64> {
    let record = lib.article(new.article_id).map_err(text)?;
    let paragraph = record
        .article
        .paragraphs
        .iter()
        .find(|p| p.id == new.pid)
        .ok_or("找不到这一段")?;
    let context = NewContext {
        article_id: new.article_id,
        sentence: duibao_learn::sentence_at(&paragraph.text, new.offset as usize),
        pid: new.pid,
        offset_cp: new.offset,
        surface: new.surface,
    };
    lib.add_word(&new.lemma, new.meaning.as_deref(), Some(&context))
        .map_err(text)
}

fn review(lib: &mut Library, id: i64, grade: Grade) -> CmdResult<()> {
    let word = lib.vocab_word(id).map_err(text)?;
    let next = duibao_learn::schedule(
        word.ease,
        word.interval_days,
        word.repetitions,
        grade,
        time::OffsetDateTime::now_utc(),
    );
    let schedule = VocabSchedule {
        ease: next.ease,
        interval_days: next.interval_days,
        repetitions: next.repetitions,
        due_at: next.due_at,
    };
    lib.review_word(id, grade as u8, &schedule).map_err(text)
}

/// 查一次记一次。词典没有的词不记。
#[tauri::command]
pub(crate) async fn lookup_word(state: State<'_, AppState>, word: String) -> CmdResult<LookupView> {
    let installed = state.dictionary.available();
    let found = if installed {
        lookup(&state.dictionary, &word)?
    } else {
        None
    };
    let record = match &found {
        Some(l) => Some(
            library(&state)?
                .record_lookup(&l.entry.word, Some(&l.entry.translation))
                .map_err(text)?,
        ),
        None => None,
    };
    Ok(LookupView {
        installed,
        lookup: found,
        word: record,
    })
}

#[tauri::command]
pub(crate) async fn add_word(state: State<'_, AppState>, word: NewWord) -> CmdResult<i64> {
    add(&mut *library(&state)?, word)
}

#[tauri::command]
pub(crate) async fn remove_word(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    library(&state)?.remove_word(id).map_err(text)
}

#[tauri::command]
pub(crate) async fn restore_word(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    library(&state)?.restore_word(id).map_err(text)
}

#[tauri::command]
pub(crate) async fn vocab_page(
    state: State<'_, AppState>,
    query: VocabQuery,
) -> CmdResult<VocabPage> {
    library(&state)?.vocab_page(&query).map_err(text)
}

#[tauri::command]
pub(crate) async fn vocab_contexts(
    state: State<'_, AppState>,
    id: i64,
) -> CmdResult<Vec<VocabContext>> {
    library(&state)?.vocab_contexts(id).map_err(text)
}

#[tauri::command]
pub(crate) async fn due_words(
    state: State<'_, AppState>,
    limit: u32,
) -> CmdResult<Vec<VocabItem>> {
    library(&state)?.due_words(limit).map_err(text)
}

#[tauri::command]
pub(crate) async fn review_word(
    state: State<'_, AppState>,
    id: i64,
    grade: Grade,
) -> CmdResult<()> {
    review(&mut *library(&state)?, id, grade)
}

/// 选中的片段最长这么多字（码点）；拆句只看这段文字，不联网、不读别的。
const SPLIT_MAX: usize = 1500;

/// 规则版拆句。每个句子一组，各段拼起来等于原文。
#[tauri::command]
pub(crate) async fn split_text(text: String) -> CmdResult<Vec<Vec<Segment>>> {
    if text.chars().count() > SPLIT_MAX {
        return Err(format!("选得太长了，请选 {SPLIT_MAX} 字以内的片段"));
    }
    Ok(duibao_learn::split_text(&RuleSplitter, &text))
}

#[derive(Serialize)]
pub(crate) struct AiStatus {
    configured: bool,
}

#[tauri::command]
pub(crate) async fn ai_status(state: State<'_, AppState>) -> CmdResult<AiStatus> {
    Ok(AiStatus {
        configured: state.ai.configured(),
    })
}

/// 没配置 AI 时直接返回，连文章都不读。读文章时不持锁等 AI。
async fn ask_ai(
    state: &State<'_, AppState>,
    purpose: Purpose,
    id: u64,
    article_id: i64,
    text: String,
) -> CmdResult<Outcome> {
    if !state.ai.configured() {
        return Ok(Outcome::NotConfigured);
    }
    let paragraphs: Vec<String> = library(state)?
        .article(article_id)
        .map_err(text_of)?
        .article
        .paragraphs
        .into_iter()
        .map(|p| p.text)
        .collect();
    let client = state.ai.clone();
    // AI 可能要等很久，放到后台线程，不占界面
    tauri::async_runtime::spawn_blocking(move || {
        duibao_learn::ask(client.as_ref(), purpose, id, &text, &paragraphs)
    })
    .await
    .map_err(|e| e.to_string())
}

/// 只发选中的文字（后端核对它确实在这篇文章里），不发别的。
#[tauri::command]
pub(crate) async fn translate_selection(
    state: State<'_, AppState>,
    id: u64,
    article_id: i64,
    text: String,
) -> CmdResult<Outcome> {
    ask_ai(&state, Purpose::Translate, id, article_id, text).await
}

#[tauri::command]
pub(crate) async fn explain_sentence(
    state: State<'_, AppState>,
    id: u64,
    article_id: i64,
    text: String,
) -> CmdResult<Outcome> {
    ask_ai(&state, Purpose::Explain, id, article_id, text).await
}

#[tauri::command]
pub(crate) async fn cancel_ai(state: State<'_, AppState>, id: u64) -> CmdResult<()> {
    state.ai.cancel(id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_reaches_the_interface() {
        let text = "The ferry company, which has operated the harbor route for forty years, said it would add two morning sailings.";
        let sent = tauri::async_runtime::block_on(split_text(text.into())).unwrap();
        let json = serde_json::to_value(&sent).unwrap();
        assert_eq!(json[0][1]["kind"], "clause");
        assert_eq!(json[0][1]["level"], 1);
        let long = "a".repeat(SPLIT_MAX + 1);
        assert!(tauri::async_runtime::block_on(split_text(long)).is_err());
    }

    /// 按界面发来的 JSON 构造，盯住字段名和评分。
    #[test]
    fn review_from_the_interface() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("库")).unwrap();
        let id = lib.add_word("pier", None, None).unwrap();
        let grade: Grade = serde_json::from_value("good".into()).unwrap();
        review(&mut lib, id, grade).unwrap();
        let word = lib.vocab_word(id).unwrap();
        assert_eq!((word.interval_days, word.repetitions), (1, 1));
        let new: NewWord = serde_json::from_value(serde_json::json!({
            "article_id": 1, "pid": "p1", "offset": 0, "surface": "piers",
            "lemma": "pier", "meaning": null
        }))
        .unwrap();
        assert!(add(&mut lib, new).is_err());
    }
}
