// 开发专用假数据，只在普通浏览器里用，内容全部编造。
// 地址后加 ?seed 会给打开的文章预放标注（含已失效和归不到文章的），?stress 再加 300 条。
// 汇总页：?seed 预放 120 条，?stress 预放 5000 条。

import { call as reader } from "../reader/mock.ts";
import type { ArticleView, IssueView, TocView } from "../reader/types.ts";
import { makeTarget } from "./range.ts";
import type {
  Annotation,
  AnnotationFacets,
  AnnotationQuery,
  Collection,
  Color,
  Mark,
  RangeTarget,
} from "./types.ts";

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

let collections: Collection[] = [];
let overviewSeed: Promise<void> | undefined;

/** 汇总页用的假数据，只放一次：挂在假书架最新一期的文章上，另有几条原期已经删掉的。 */
const seedOverview = () => (overviewSeed ??= addOverviewMarks());

async function addOverviewMarks() {
  const flags = new URLSearchParams(location.search);
  if (!(flags.has("seed") || flags.has("stress"))) return;
  const [issue] = (await reader("list_issues", {})) as IssueView[];
  const toc = (await reader("get_toc", { issueId: issue.id })) as TocView;
  const articles = toc.toc.sections.flatMap((s) => s.articles).slice(0, 6);
  const count = flags.has("stress") ? 5000 : 120;
  for (let i = 0; i < count; i++) {
    const article = articles[i % articles.length];
    const gone = i % 40 === 7;
    const quote = `Made-up sentence number ${i + 1} about the lantern festival.`;
    const mark = make(
      `over-${i}`,
      i % 6,
      {
        scope: "range",
        start: { paragraph_id: "p2", offset: 0 },
        end: { paragraph_id: "p2", offset: 20 },
        quote,
        prefix: "",
        suffix: "",
        anchored: i % 17 !== 3,
      },
      article.title,
    );
    mark.source.paper = issue.paper;
    mark.source.date = gone ? "2001-01-01" : issue.date;
    mark.source.article_slug = gone ? "A1-gone" : String(article.id);
    mark.tags = i % 5 ? [] : ["示例标签"];
    mark.note_markdown = i % 9 ? null : "编造的笔记";
    if (i % 23 === 11) mark.deleted_at = "2030-01-02T00:00:00Z";
    marks.push({ articleId: article.id, mark, orphan: gone });
  }
}

function matches({ mark }: (typeof marks)[number], q: AnnotationQuery) {
  const t = mark.target;
  const s = mark.source;
  const words = q.keyword.toLowerCase().split(/\s+/).filter(Boolean);
  const text = [t.scope === "range" ? t.quote : "", mark.note_markdown, s.title]
    .join("\n")
    .toLowerCase();
  return (
    (mark.deleted_at !== null) === q.deleted &&
    (!q.unanchored || (t.scope === "range" && !t.anchored)) &&
    (q.color_id === null || mark.color?.id === q.color_id) &&
    (q.tag === null || mark.tags.includes(q.tag)) &&
    (q.paper === null || s.paper === q.paper) &&
    (q.date === null || s.date === q.date) &&
    (q.slug === null || s.article_slug === q.slug) &&
    words.every((w) => text.includes(w))
  );
}

async function page(q: AnnotationQuery) {
  const found = marks.filter((m) => matches(m, q));
  const issues = (await reader("list_issues", {})) as IssueView[];
  return {
    total: found.length,
    items: found.slice(q.offset, q.offset + (q.limit || 50)).map((m) => {
      const issue = issues.find(
        (i) => i.paper === m.mark.source.paper && i.date === m.mark.source.date,
      );
      return {
        annotation: { ...m.mark },
        issue_id: issue?.id ?? null,
        article_id: m.orphan || m.mark.target.scope === "issue" ? null : m.articleId,
      };
    }),
  };
}

function facets(): AnnotationFacets {
  const all = marks.map((m) => m.mark);
  const unique = <T>(list: T[], key: (item: T) => unknown) => [
    ...new Map(list.map((item) => [key(item), item])).values(),
  ];
  return {
    colors: colors.filter((c) => all.some((a) => a.color?.id === c.id)),
    tags: [...new Set(all.flatMap((a) => a.tags))].sort(),
    issues: unique(
      all.map((a) => ({ paper: a.source.paper, date: a.source.date })),
      (i) => `${i.paper} ${i.date}`,
    ),
    articles: unique(
      all
        .filter((a) => a.source.article_slug !== null)
        .map((a) => ({
          paper: a.source.paper,
          date: a.source.date,
          slug: a.source.article_slug!,
          title: a.source.title ?? "",
        })),
      (a) => `${a.date} ${a.slug}`,
    ),
  };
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
    case "annotation_page":
      await seedOverview();
      return page(args.query as AnnotationQuery);
    case "annotation_facets":
      await seedOverview();
      return facets();
    case "list_collections":
      return [...collections];
    case "save_collection": {
      const id = (args.id as number) || Math.max(0, ...collections.map((c) => c.id)) + 1;
      const saved = {
        id,
        name: (args.name as string).trim(),
        filter: args.filter as AnnotationQuery,
        created_at: new Date().toISOString(),
      };
      collections = [...collections.filter((c) => c.id !== id), saved];
      return id;
    }
    case "delete_collection":
      collections = collections.filter((c) => c.id !== args.id);
      return;
    case "tag_annotations": {
      const { ids, tag, add } = args as { ids: string[]; tag: string; add: boolean };
      let changed = 0;
      for (const m of marks) {
        if (!ids.includes(m.mark.id) || m.mark.tags.includes(tag) === add) continue;
        const tags = add ? [...m.mark.tags, tag] : m.mark.tags.filter((t) => t !== tag);
        m.mark = { ...m.mark, tags };
        changed++;
      }
      return changed;
    }
    default:
      throw new Error(`假数据没有这个命令：${command}`);
  }
}
