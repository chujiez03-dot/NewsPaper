// 把段内偏移变成 DOM Range。只读 DOM，不改它：段落元素的文字和节点保持原样。

import type { Segment } from "./range.ts";
import type { Color } from "./types.ts";

/** 用得到的那部分 Node，测试里用假对象代替。 */
export interface NodeLike {
  nodeType: number;
  textContent: string | null;
  childNodes: ArrayLike<NodeLike>;
}

export interface RangeLike {
  setStart(node: never, offset: number): void;
  setEnd(node: never, offset: number): void;
}

/** 元素里第 `utf16` 个单元在哪个文本节点。超出末尾返回 null。 */
export function textPoint(
  root: NodeLike,
  utf16: number,
  end = false,
): { node: NodeLike; offset: number } | null {
  let left = utf16;
  const walk = (node: NodeLike): { node: NodeLike; offset: number } | null => {
    if (node.nodeType === 3) {
      const length = node.textContent?.length ?? 0;
      // 范围的终点可以落在节点末尾，起点要落在下一个节点开头
      if (left < length || (end && left === length)) return { node, offset: left };
      left -= length;
      return null;
    }
    for (let i = 0; i < node.childNodes.length; i++) {
      const found = walk(node.childNodes[i]);
      if (found) return found;
    }
    return null;
  };
  return walk(root);
}

/**
 * 段落现在不在页面上（还没渲染、被卸载）就跳过；
 * 它回来后再调一次即可补上，所以调用方在正文节点变化时重画。
 */
export function rangesFor<R extends RangeLike>(
  segments: Segment[],
  find: (pid: string) => NodeLike | null | undefined,
  create: () => R,
): R[] {
  const out: R[] = [];
  for (const s of segments) {
    const el = find(s.pid);
    if (!el) continue;
    const from = textPoint(el, s.from);
    const to = textPoint(el, s.to, true);
    if (!from || !to) continue;
    const range = create();
    range.setStart(from.node as never, from.offset);
    range.setEnd(to.node as never, to.offset);
    out.push(range);
  }
  return out;
}

const HEX = /^#[0-9a-f]{3,8}$/i;
const safe = (hex: string) => (HEX.test(hex) ? hex : "#9e9e9e");

/** 一种颜色的样子，工具条上的名字和正文里的高亮用同一套。`mix` 是底色浓度。 */
export function markCss(color: Color, mix: number): string {
  const hex = safe(color.hex);
  if (color.style === "highlight") {
    return `background-color: color-mix(in srgb, ${hex} ${mix}%, transparent)`;
  }
  const line = color.style === "wavy" ? "wavy" : "solid";
  return `text-decoration: underline ${line} ${hex} ${color.style === "wavy" ? 2 : 3}px`;
}

export const highlightName = (colorId: number) => `dub-c${colorId}`;

/** `::highlight()` 规则；深色主题用淡一些的底色。 */
export function highlightCss(colors: Color[]): string {
  const byId = new Map(colors.map((c) => [c.id, c]));
  return [...byId.values()]
    .map((c) => {
      const pseudo = `::highlight(${highlightName(c.id)})`;
      const dark = `:root:is([data-theme="dark"], [data-theme="black"]) *${pseudo}`;
      return `*${pseudo} { ${markCss(c, 55)} }\n${dark} { ${markCss(c, 35)} }`;
    })
    .join("\n");
}
