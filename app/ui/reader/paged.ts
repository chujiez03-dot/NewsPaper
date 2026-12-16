// 分页模式的纯计算。正文排成横向的多栏，一栏就是一页。

export const PAGE_GAP = 40;

/** 段落从第几页到第几页（从 0 起）。 */
export interface Span {
  pid: string;
  first: number;
  last: number;
}

/** `x` 是相对正文第一页左边缘的横坐标，`width` 是一页的宽。 */
export const pageOf = (x: number, width: number) =>
  Math.max(0, Math.floor((x + 1) / (width + PAGE_GAP)));

export const pageCount = (scrollWidth: number, width: number) =>
  Math.max(1, Math.round((scrollWidth + PAGE_GAP) / (width + PAGE_GAP)));

/** 这一页算作「当前」的段落：优先本页开头的，其次跨过来的，再次前面最近的。 */
export function pidOnPage(spans: Span[], page: number): string | null {
  const found =
    spans.find((s) => s.first === page) ??
    spans.find((s) => s.first < page && s.last >= page) ??
    spans.filter((s) => s.first < page).at(-1);
  return found?.pid ?? null;
}

export const covers = (span: Span, page: number) => span.first <= page && page <= span.last;

export const pagedFraction = (page: number, pages: number) =>
  pages <= 1 ? 1 : Math.min(1, Math.max(0, page / (pages - 1)));
