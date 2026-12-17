// 本期目录的分组和键盘移动，以及阅读时侧栏的显隐。

import type { ArticleEntry, TocSection } from "./types.ts";

export const SIDEBAR_WIDTH = 260;
/** 内容区不小于这个宽度时默认展开（1366 px 屏缩放 125% 起就收起） */
const WIDE = 1100;
/** 分屏右侧要求的最小宽度 */
export const SPLIT_MIN = 900;

export type SidebarRow =
  | { id: string; type: "group"; name: string; count: number; open: boolean }
  | { id: string; type: "article"; article: ArticleEntry };

/** 没有版面名的分组显示的文字 */
export const NO_SECTION = "未分版";
export const groupLabel = (name: string): string => name.trim() || NO_SECTION;

/** 按栏目分组，保持目录顺序；收起的栏目只有标题行。 */
export function sidebarRows(sections: TocSection[], closed: ReadonlySet<string>): SidebarRow[] {
  return sections.flatMap(({ name, articles }): SidebarRow[] => {
    const open = !closed.has(name);
    return [
      { id: `g:${name}`, type: "group", name, count: articles.length, open },
      ...(open ? articles.map((article) => ({ id: `a${article.id}`, type: "article" as const, article })) : []),
    ];
  });
}

/** 上下键的下一行；到头就停住。`from` 不在列表里时从第一行开始。 */
export function stepRow(rows: SidebarRow[], from: string, delta: 1 | -1): string | null {
  if (!rows.length) return null;
  const i = rows.findIndex((r) => r.id === from);
  const next = i < 0 ? 0 : Math.min(rows.length - 1, Math.max(0, i + delta));
  return rows[next].id;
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
