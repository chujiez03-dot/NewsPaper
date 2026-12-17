// 按 docs/contracts/annotation.schema.json 手写；字段名与 JSON 一致。

import type { SourceRegion } from "../reader/types.ts";

export type MarkStyle = "highlight" | "underline" | "wavy";

export interface Color {
  id: number;
  name: string;
  hex: string;
  style: MarkStyle;
  hotkey: number | null;
}

export interface Position {
  paragraph_id: string;
  /** 段内偏移，按 Unicode 码点计 */
  offset: number;
}

export interface RangeTarget {
  scope: "range";
  start: Position;
  /** 不含该位置 */
  end: Position;
  quote: string;
  prefix: string;
  suffix: string;
  anchored: boolean;
}

export type Target = RangeTarget | { scope: "article" } | { scope: "issue" };

export interface Source {
  paper: string;
  date: string;
  volume: string | null;
  number: string | null;
  page_label: string | null;
  section: string | null;
  article_slug: string | null;
  title: string | null;
  subtitle: string | null;
  authors: string[];
  regions: SourceRegion[];
}

export interface Annotation {
  schema_version: number;
  id: string;
  target: Target;
  color: Color | null;
  tags: string[];
  note_markdown: string | null;
  source: Source;
  reading_seconds: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
  /** 由 library 生成；保存时传空串 */
  permalink: string;
}

/** 划线标注 */
export type Mark = Annotation & { target: RangeTarget; color: Color };

/** 整篇或整期笔记 */
export type Note = Annotation & { target: { scope: "article" | "issue" }; color: null };

export const isMark = (a: Annotation): a is Mark => a.target.scope === "range";

export interface ArticleAnnotations {
  own: Mark[];
  article_notes: Note[];
  issue_notes: Note[];
  /** 同一期里文章已经对不上号的划线和整篇笔记 */
  orphans: (Mark | Note)[];
}
