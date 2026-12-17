// 按 crates/learn 和 crates/library/src/vocab.rs 手写；字段名与 JSON 一致。

import type { Source } from "../annotate/types.ts";

export type Frequency = "common" | "medium" | "rare";

export interface Entry {
  word: string;
  phonetic: string;
  translation: string;
  definition: string;
  collins: number;
  exams: string[];
  frequency: Frequency;
}

export interface Lookup {
  entry: Entry;
  /** 原词自己的词条（left 之于 leave） */
  surface: Entry | null;
}

export interface VocabWord {
  id: number;
  lemma: string;
  meaning: string | null;
  lookup_count: number;
  in_book: boolean;
  ease: number;
  interval_days: number;
  repetitions: number;
  due_at: string | null;
  created_at: string;
}

export interface VocabContext {
  surface: string;
  sentence: string;
  article_id: number | null;
  issue_id: number | null;
  pid: string | null;
  source: Source;
  created_at: string;
}

export interface VocabItem {
  word: VocabWord;
  context: VocabContext | null;
}

export interface VocabPage {
  total: number;
  due: number;
  items: VocabItem[];
}

export interface LookupView {
  installed: boolean;
  lookup: Lookup | null;
  word: VocabWord | null;
}

export interface NewWord {
  article_id: number;
  pid: string;
  /** 按码点计 */
  offset: number;
  surface: string;
  lemma: string;
  meaning: string | null;
}

export type Grade = "again" | "hard" | "good";

export type SegmentKind = "main" | "coordinate" | "clause" | "aside";

/** 拆句的一段；各段的 text 拼起来等于原文 */
export interface Segment {
  text: string;
  level: 0 | 1;
  kind: SegmentKind;
}

/** AI 请求的结果；失败也是结果，不抛错 */
export type AiOutcome =
  | { status: "ok"; text: string }
  | { status: "not_configured" }
  | { status: "cancelled" }
  | { status: "failed"; message: string };
