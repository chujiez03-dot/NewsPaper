// 原版对照的纯计算：坐标换算、点击命中、缩放。

import type { ArticleRegions, SourceRegion } from "./types.ts";

/** 页面图是 150 dpi（importer 的 PAGE_DPI），坐标是 pt（1/72 英寸）。 */
export const PX_PER_PT = 150 / 72;

export const SCALE = { min: 0.2, max: 3, step: 1.25 };

export const clampScale = (s: number) => Math.min(SCALE.max, Math.max(SCALE.min, s));

type Rect = SourceRegion["rect"];

export interface Target {
  articleId: number;
  /** 点在标题等非段落区域时为 null */
  pid: string | null;
}

const contains = (r: Rect, x: number, y: number) =>
  x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height;

/** 页面上 (x, y) pt 处是哪篇文章。段落优先于整篇区域，重叠时取面积最小的。 */
export function hitTest(
  index: ArticleRegions[],
  label: string,
  x: number,
  y: number,
): Target | null {
  let best: (Target & { rank: number; area: number }) | null = null;
  const consider = (regions: SourceRegion[], target: Target, rank: number) => {
    for (const { page_label, rect } of regions) {
      if (page_label !== label || !contains(rect, x, y)) continue;
      const area = rect.width * rect.height;
      if (!best || rank < best.rank || (rank === best.rank && area < best.area)) {
        best = { ...target, rank, area };
      }
    }
  };
  for (const a of index) {
    for (const p of a.paragraphs) consider(p.regions, { articleId: a.article_id, pid: p.pid }, 0);
    consider(a.regions, { articleId: a.article_id, pid: null }, 1);
  }
  const found = best as (Target & { rank: number; area: number }) | null;
  return found && { articleId: found.articleId, pid: found.pid };
}

/**
 * 对照时要高亮的区域和要翻到的版。没有段落（停在文章开头）时用第一个有区域的段落；
 * 这一段没有区域时不高亮，翻到文章起始版。
 */
export function locate(
  index: ArticleRegions[],
  articleId: number,
  pid: string | null,
): { label: string | null; regions: SourceRegion[] } {
  const article = index.find((a) => a.article_id === articleId);
  if (!article) return { label: null, regions: [] };
  const paragraph = pid
    ? article.paragraphs.find((p) => p.pid === pid)
    : article.paragraphs.find((p) => p.regions.length);
  const regions = paragraph?.regions ?? [];
  return { label: regions[0]?.page_label ?? article.regions[0]?.page_label ?? null, regions };
}

/** 区域在页面图上的百分比位置。`width` `height` 是图片的像素尺寸。 */
export function box(rect: Rect, width: number, height: number) {
  return {
    left: ((rect.x * PX_PER_PT) / width) * 100,
    top: ((rect.y * PX_PER_PT) / height) * 100,
    width: ((rect.width * PX_PER_PT) / width) * 100,
    height: ((rect.height * PX_PER_PT) / height) * 100,
  };
}

/** 缩放后让指针下的那一点不动。`at` 是指针相对可视区左上角的位置。 */
export const scrollAfterZoom = (scroll: number, at: number, ratio: number) =>
  (scroll + at) * ratio - at;
