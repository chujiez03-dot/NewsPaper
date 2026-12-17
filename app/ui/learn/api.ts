// 和 src-tauri 的接线。开发时在普通浏览器里打开（没有 Tauri）则用假数据。

import { invoke, isTauri } from "@tauri-apps/api/core";
import type {
  AiOutcome,
  Grade,
  Segment,
  LookupView,
  NewWord,
  VocabContext,
  VocabItem,
  VocabPage,
} from "./types.ts";

// 发布版里 DEV 为 false，假数据整段被去掉
const mock = import.meta.env.DEV && !isTauri() ? await import("./mock.ts") : null;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? (mock.call(command, args ?? {}) as Promise<T>) : invoke<T>(command, args);
}

export const lookupWord = (word: string) => call<LookupView>("lookup_word", { word });
export const addWord = (word: NewWord) => call<number>("add_word", { word });
export const removeWord = (id: number) => call<void>("remove_word", { id });
export const restoreWord = (id: number) => call<void>("restore_word", { id });
export const vocabPage = (keyword: string, offset: number, limit: number) =>
  call<VocabPage>("vocab_page", { query: { keyword, offset, limit } });
export const vocabContexts = (id: number) => call<VocabContext[]>("vocab_contexts", { id });
export const dueWords = (limit: number) => call<VocabItem[]>("due_words", { limit });
export const splitText = (text: string) => call<Segment[][]>("split_text", { text });
export const aiStatus = () => call<{ configured: boolean }>("ai_status");
/** 只传选中的文字和它所在的文章；后端会核对文字确实在这篇文章里 */
export const translateSelection = (id: number, articleId: number, text: string) =>
  call<AiOutcome>("translate_selection", { id, articleId, text });
export const explainSentence = (id: number, articleId: number, text: string) =>
  call<AiOutcome>("explain_sentence", { id, articleId, text });
export const cancelAi = (id: number) => call<void>("cancel_ai", { id });
export const reviewWord = (id: number, grade: Grade) => call<void>("review_word", { id, grade });
