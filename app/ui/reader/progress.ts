// 阅读位置、目录顺序、版面过滤等纯计算。

import type { ArticleEntry, PageSummary, Progress, TocSection } from "./types.ts";

/** 段落相对阅读区顶部的位置。 */
export interface Box {
  pid: string;
  top: number;
  bottom: number;
}

/** 当前读到的段落和它顶部的偏移；还没滚到正文时为 null。 */
export function anchorOf(boxes: Box[], scrollTop: number): { pid: string; offset: number } | null {
  if (scrollTop <= 0) return null;
  const box = boxes.find((b) => b.bottom > 8);
  return box ? { pid: box.pid, offset: box.top } : null;
}

/** 文章里的一个位置：段落和它顶部相对阅读区的偏移。null 表示文章开头。 */
export type Place = { pid: string; offset: number } | null;

/** 对照原版时算作「当前」的段落：只露出一点底边的不算。停在开头时为 null。 */
export function currentPid(boxes: Box[], scrollTop: number): string | null {
  if (scrollTop <= 0) return null;
  return boxes.find((b) => b.bottom > 60)?.pid ?? null;
}

export function fractionOf(scrollTop: number, scrollHeight: number, viewport: number): number {
  const max = scrollHeight - viewport;
  if (max <= 1) return 1;
  return Math.min(1, Math.max(0, scrollTop / max));
}

export const isFinished = (fraction: number) => fraction >= 0.98;

/** 重新打开时要回到的段落。读完过且停在末尾的从头开始。 */
export function resumePid(progress: Progress | null): string | null {
  if (!progress?.pid || progress.fraction <= 0.01) return null;
  if (progress.finished && isFinished(progress.fraction)) return null;
  return progress.pid;
}

export function nextArticle(sections: TocSection[], id: number): ArticleEntry | null {
  const all = sections.flatMap((s) => s.articles);
  const i = all.findIndex((a) => a.id === id);
  return i < 0 ? null : (all[i + 1] ?? null);
}

/** 按每分钟 150 词估算（中文母语读者的偏慢速度）。 */
export const readingMinutes = (words: number) => Math.max(1, Math.round(words / 150));

export const PAGE_KIND_NAMES: Record<PageSummary["kind"], string> = {
  news: "新闻",
  data: "数据页",
  ad: "广告",
  other: "其他",
};

export function visiblePages(pages: PageSummary[], showAds: boolean): PageSummary[] {
  return showAds ? pages : pages.filter((p) => p.kind !== "ad");
}
