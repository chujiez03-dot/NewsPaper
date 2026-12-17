// 笔记和标签的纯逻辑：新建整篇 / 整期笔记、整理标签、一次编辑过程的存取。

import type { ArticleView, IssueView } from "../reader/types.ts";
import type { Annotation, Color, Note, Source } from "./types.ts";

export type IssueInfo = Pick<IssueView, "paper" | "volume" | "number">;

export interface Draft {
  text: string;
  tags: string[];
}

export const NOTE_COLOR = "笔记";

/** 写笔记时新划的线归哪一类：名叫「笔记」的；用户删掉或改名了才用 `fallback`。 */
export const noteColor = (colors: Color[], fallback: Color | undefined) =>
  colors.find((c) => c.name === NOTE_COLOR) ?? fallback;

/** 去掉空白和开头的 #，不分大小写去重（和数据库一致）。 */
export function cleanTags(tags: string[]): string[] {
  const seen = new Map<string, string>();
  for (const raw of tags) {
    const tag = raw.trim().replace(/^[#＃]+/, "").trim();
    if (tag && !seen.has(tag.toLowerCase())) seen.set(tag.toLowerCase(), tag);
  }
  return [...seen.values()];
}

export function newNote(
  scope: "article" | "issue",
  article: ArticleView["record"]["article"],
  issue: IssueInfo,
  seconds: number,
): Note {
  const now = new Date().toISOString();
  const one = scope === "article";
  const source: Source = {
    paper: issue.paper,
    date: article.issue_date,
    volume: issue.volume,
    number: issue.number,
    page_label: one ? article.page_label : null,
    section: one ? article.section : null,
    article_slug: one ? article.slug : null,
    title: one ? article.title : null,
    subtitle: one ? article.subtitle : null,
    authors: one ? article.authors : [],
    regions: [],
  };
  return {
    schema_version: 1,
    id: crypto.randomUUID(),
    target: { scope },
    color: null,
    tags: [],
    note_markdown: null,
    source,
    reading_seconds: one ? seconds : 0,
    created_at: now,
    updated_at: now,
    deleted_at: null,
    permalink: "",
  };
}

export interface Store {
  save: (a: Annotation) => Promise<void>;
  remove: (id: string) => Promise<void>;
}

/**
 * 编辑一条标注的笔记和标签。`stored` 表示它已经在库里。
 * 还没写东西的新笔记不落库；整篇、整期笔记清空后关闭就删掉，划线本身保留。
 */
export function noteSession(
  start: Annotation,
  stored: boolean,
  store: Store,
  changed: (a: Annotation) => void,
  removed: (id: string) => void,
) {
  let current = start;
  return {
    get current() {
      return current;
    },
    async save(draft: Draft) {
      const note = draft.text.trim() ? draft.text : null;
      const tags = cleanTags(draft.tags);
      if (!stored && !note && !tags.length) return;
      const next = { ...current, note_markdown: note, tags, updated_at: new Date().toISOString() };
      await store.save(next);
      current = next;
      stored = true;
      changed(next);
    },
    async finish() {
      if (!stored || current.target.scope === "range") return;
      if (current.note_markdown || current.tags.length) return;
      await store.remove(current.id);
      stored = false;
      removed(current.id);
    },
  };
}

export type NoteSession = ReturnType<typeof noteSession>;
