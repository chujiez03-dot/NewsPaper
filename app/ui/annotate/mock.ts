// 开发专用假数据，只在普通浏览器里用，内容全部编造。
// 地址后加 ?seed 会给打开的文章预放标注（含已失效和归不到文章的），?stress 再加 300 条。

import { call as reader } from "../reader/mock.ts";
import type { ArticleView } from "../reader/types.ts";
import { makeTarget } from "./range.ts";
import type { Annotation, Color, Mark, RangeTarget } from "./types.ts";

let colors: Color[] = [
  ["引文", "#7cc576", "highlight"],
  ["重点", "#f08080", "highlight"],
  ["例子", "#7fb2e5", "highlight"],
  ["疑问", "#f5d76e", "highlight"],
  ["数据", "#9b72c0", "underline"],
  ["笔记", "#9e9e9e", "underline"],
].map(([name, hex, style], i) => ({
  id: i + 1,
  name,
  hex,
  style: style as Color["style"],
  hotkey: i + 1,
}));

let marks: { articleId: number; mark: Annotation; orphan?: boolean }[] = [];
const seeded = new Set<number>();
let lastLoaded = 0;

function make(id: string, color: number, target: RangeTarget, title: string): Mark {
  return {
    schema_version: 1,
    id,
    target,
    color: colors[color],
    tags: [],
    note_markdown: null,
    source: {
      paper: "示例日报",
      date: "2030-01-01",
      volume: null,
      number: null,
      page_label: "A1",
      section: null,
      article_slug: null,
      title,
      subtitle: null,
      authors: [],
      regions: [],
    },
    reading_seconds: 0,
    created_at: "2030-01-01T00:00:00Z",
    updated_at: "2030-01-01T00:00:00Z",
    deleted_at: null,
    permalink: "",
  };
}

async function seed(articleId: number) {
  const flags = new URLSearchParams(location.search);
  if (seeded.has(articleId) || !(flags.has("seed") || flags.has("stress"))) return;
  seeded.add(articleId);
  const view = (await reader("get_article", { articleId })) as ArticleView;
  const ps = view.record.article.paragraphs;
  const range = (p: number, from: number, to: number) =>
    makeTarget(ps, { pid: ps[p].id, utf16: from }, { pid: ps[p].id, utf16: to })!;
  const add = (color: number, target: RangeTarget, orphan = false) => {
    const id = `seed-${articleId}-${marks.length}`;
    const title = orphan ? "A Made-Up Older Article" : view.record.article.title;
    marks.push({ articleId, mark: make(id, color, target, title), orphan });
  };
  add(0, range(0, 0, 40));
  const lost = { ...range(2, 0, 30), quote: "A made-up sentence that is no longer there." };
  add(1, { ...lost, anchored: false });
  add(2, { ...lost, anchored: false }, true);
  if (flags.has("stress")) {
    for (let i = 0; i < 300; i++) {
      const p = i % ps.length;
      const from = (i * 7) % Math.max(1, ps[p].text.length - 30);
      add(i % 6, range(p, from, from + 25));
    }
  }
}

export async function call(command: string, args: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case "list_colors":
      return colors.map((c) => ({ ...c }));
    case "save_color": {
      const color = { ...(args.color as Color) };
      if (!color.name.trim()) throw new Error("颜色名称要 1 到 12 个字");
      if (!color.id && colors.length >= 9) throw new Error("最多 9 种颜色");
      color.id ||= Math.max(...colors.map((c) => c.id)) + 1;
      if (color.hotkey) {
        colors = colors.map((c) => (c.hotkey === color.hotkey ? { ...c, hotkey: null } : c));
      }
      const found = colors.some((c) => c.id === color.id);
      colors = found ? colors.map((c) => (c.id === color.id ? color : c)) : [...colors, color];
      // 标注里带的颜色跟着变
      marks = marks.map((m) =>
        m.mark.color?.id === color.id ? { ...m, mark: { ...m.mark, color } } : m,
      );
      return color.id;
    }
    case "delete_color":
      if (colors.length <= 1) throw new Error("至少要留一种颜色");
      colors = colors.filter((c) => c.id !== args.id);
      return;
    case "list_tags":
      return [...new Set(["示例标签", ...marks.flatMap((m) => m.mark.tags)])].sort();
    case "open_link":
      console.info("假数据：打开链接", args.url);
      return;
    case "article_annotations": {
      const articleId = args.articleId as number;
      lastLoaded = articleId;
      await seed(articleId);
      const here = marks.filter((m) => m.articleId === articleId && !m.mark.deleted_at);
      const found = here.filter((m) => !m.orphan).map((m) => m.mark);
      return {
        own: found.filter((m) => m.target.scope === "range"),
        article_notes: found.filter((m) => m.target.scope === "article"),
        issue_notes: marks
          .filter((m) => m.mark.target.scope === "issue" && !m.mark.deleted_at)
          .map((m) => m.mark),
        orphans: here.filter((m) => m.orphan).map((m) => m.mark),
      };
    }
    case "save_annotation": {
      const mark = args.annotation as Annotation;
      const found = marks.find((m) => m.mark.id === mark.id);
      if (found) found.mark = mark;
      // 新标注总是记在刚打开的那一篇上
      else marks = [...marks, { articleId: lastLoaded, mark }];
      return;
    }
    case "delete_annotation":
    case "restore_annotation": {
      const found = marks.find((m) => m.mark.id === args.id);
      if (!found) throw new Error("没有这条标注");
      const deleted_at = command === "delete_annotation" ? new Date().toISOString() : null;
      found.mark = { ...found.mark, deleted_at };
      return;
    }
    default:
      throw new Error(`假数据没有这个命令：${command}`);
  }
}
