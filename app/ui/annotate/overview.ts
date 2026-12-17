// 汇总页的纯逻辑：筛选条件、分页、主题本。

import type { AnnotationQuery, ArticleOption, Collection, IssueOption } from "./types.ts";

export const PAGE_SIZE = 50;

/**
 * 回不到原文时给汇总页一条的标记；回得去返回 null。
 * 这一期删了（issue_id 为空）是「原文已删除」，不能跳转；期还在、只是这篇文章没了，是另一回事。
 */
export function goneLabel(
  row: { issue_id: number | null; article_id: number | null },
  scope: "range" | "article" | "issue",
): string | null {
  if (row.issue_id === null) return "原文已删除";
  if (scope !== "issue" && row.article_id === null) return "原文章不在资料库";
  return null;
}

/** 界面上能改的条件，也是主题本保存的内容 */
export type Filter = Pick<
  AnnotationQuery,
  "color_id" | "tag" | "paper" | "date" | "slug" | "keyword" | "unanchored"
>;

export const emptyFilter = (): Filter => ({
  color_id: null,
  tag: null,
  paper: null,
  date: null,
  slug: null,
  keyword: "",
  unanchored: false,
});

export const toQuery = (filter: Filter, deleted: boolean, page: number): AnnotationQuery => ({
  ...filter,
  deleted,
  offset: page * PAGE_SIZE,
  limit: PAGE_SIZE,
});

/** 主题本里存的查询 → 筛选条件（去掉分页） */
export function fromSaved(query: AnnotationQuery): Filter {
  const filter = emptyFilter();
  for (const key of Object.keys(filter) as (keyof Filter)[]) {
    Object.assign(filter, { [key]: query[key] ?? filter[key] });
  }
  return filter;
}

export const sameFilter = (a: Filter, b: Filter) =>
  (Object.keys(emptyFilter()) as (keyof Filter)[]).every((key) =>
    key === "keyword" ? a.keyword.trim() === b.keyword.trim() : a[key] === b[key],
  );

export const isEmpty = (filter: Filter) => sameFilter(filter, emptyFilter());

/** 只按标签筛选时返回这个标签：往这种主题本里加标注，只要打标签。 */
export const onlyTag = (filter: Filter): string | null =>
  filter.tag !== null && sameFilter(filter, { ...emptyFilter(), tag: filter.tag })
    ? filter.tag
    : null;

/** 可以手工收录的主题本 */
export const tagCollections = (all: Collection[]) =>
  all.filter((c) => onlyTag(fromSaved(c.filter)) !== null);

export const pageCount = (total: number) => Math.max(1, Math.ceil(total / PAGE_SIZE));

// 下拉框的值是字符串
export const issueKey = (o: IssueOption) => JSON.stringify([o.paper, o.date]);
export const articleKey = (o: ArticleOption) => JSON.stringify([o.paper, o.date, o.slug]);

export const issueValue = (f: Filter) =>
  f.paper !== null && f.date !== null ? JSON.stringify([f.paper, f.date]) : "";
export const articleValue = (f: Filter) =>
  f.slug !== null ? JSON.stringify([f.paper, f.date, f.slug]) : "";

/** 换期数时文章条件清掉 */
export function chooseIssue(filter: Filter, key: string): Filter {
  const [paper, date] = key ? (JSON.parse(key) as string[]) : [null, null];
  return { ...filter, paper, date, slug: null };
}

/** 选文章连期数一起定；选「全部」只去掉文章 */
export function chooseArticle(filter: Filter, key: string): Filter {
  if (!key) return { ...filter, slug: null };
  const [paper, date, slug] = JSON.parse(key) as string[];
  return { ...filter, paper, date, slug };
}

export const articlesOf = (all: ArticleOption[], filter: Filter) =>
  filter.date === null
    ? all
    : all.filter((a) => a.paper === filter.paper && a.date === filter.date);

/** 离开汇总页再回来时保持原样 */
export interface OverviewMemory {
  filter: Filter;
  deleted: boolean;
  page: number;
  scroll: number;
}

export const newOverviewMemory = (): OverviewMemory => ({
  filter: emptyFilter(),
  deleted: false,
  page: 0,
  scroll: 0,
});
