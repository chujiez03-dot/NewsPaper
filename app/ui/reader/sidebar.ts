// 阅读时左侧「本期目录」的分组和显隐。

import type { ArticleEntry, TocSection } from "./types.ts";

export const SIDEBAR_WIDTH = 260;
/** 内容区不小于这个宽度时默认展开（1366 px 屏缩放 125% 起就收起） */
const WIDE = 1100;
/** 分屏右侧要求的最小宽度 */
export const SPLIT_MIN = 900;

export type SidebarRow =
  | { id: string; type: "group"; name: string }
  | { id: string; type: "article"; article: ArticleEntry };

/** 按版面字母分组（A 版、B 版……），组和组内都保持目录顺序。 */
export function sidebarRows(sections: TocSection[]): SidebarRow[] {
  const groups = new Map<string, ArticleEntry[]>();
  for (const article of sections.flatMap((s) => s.articles)) {
    const letter = /^[A-Za-z]+/.exec(article.page_label)?.[0].toUpperCase();
    const name = letter ? `${letter} 版` : "其他";
    const list = groups.get(name);
    if (list) list.push(article);
    else groups.set(name, [article]);
  }
  return [...groups].flatMap(([name, articles]) => [
    { id: `g:${name}`, type: "group" as const, name },
    ...articles.map((article) => ({ id: `a${article.id}`, type: "article" as const, article })),
  ]);
}

/** 开着分屏，但放不下「目录 + 正文 + 原版」。 */
export function splitTight(split: boolean, width: number): boolean {
  return split && width >= SPLIT_MIN && width - SIDEBAR_WIDTH < SPLIT_MIN;
}

/**
 * `stored` 是记住的选择（null = 没选过，按宽度）。
 * 分屏放不下时目录让位，只有临时打开（`peek`）才显示。
 */
export function sidebarShown(
  stored: boolean | null,
  width: number,
  split: boolean,
  peek: boolean,
): boolean {
  if (splitTight(split, width)) return peek;
  return stored ?? width >= WIDE;
}
