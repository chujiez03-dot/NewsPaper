// DOM 选区、鼠标位置 → 段落里的 UTF-16 偏移；弹出框的摆放。

import type { Point } from "./range.ts";

const paragraphs = (root: Element) => [...root.querySelectorAll<HTMLElement>("[data-pid]")];

export const paragraphElements = (root: Element) =>
  new Map(paragraphs(root).map((el) => [el.dataset.pid!, el]));

function offsetIn(el: Element, node: Node, offset: number): number {
  const range = document.createRange();
  range.selectNodeContents(el);
  range.setEnd(node, offset);
  return range.toString().length;
}

/** 选区落在段落里的部分。段落以外的字（标题、图注、按钮）不算。 */
export function selectionPoints(root: Element, range: Range): { from: Point; to: Point } | null {
  const touched = paragraphs(root).filter((el) => range.intersectsNode(el));
  const first = touched[0];
  const last = touched[touched.length - 1];
  if (!first) return null;
  const { startContainer, startOffset, endContainer, endOffset } = range;
  return {
    from: {
      pid: first.dataset.pid!,
      utf16: first.contains(startContainer) ? offsetIn(first, startContainer, startOffset) : 0,
    },
    to: {
      pid: last.dataset.pid!,
      utf16: last.contains(endContainer)
        ? offsetIn(last, endContainer, endOffset)
        : last.textContent!.length,
    },
  };
}

/** 屏幕上一点对应的插入点。 */
export function pointAt(root: Element, x: number, y: number): Point | null {
  const caret = document.caretPositionFromPoint(x, y);
  if (!caret) return null;
  const node = caret.offsetNode;
  const el = (node instanceof Element ? node : node.parentElement)?.closest<HTMLElement>(
    "[data-pid]",
  );
  if (!el || !root.contains(el)) return null;
  return { pid: el.dataset.pid!, utf16: offsetIn(el, node, caret.offset) };
}

export interface Anchor {
  left: number;
  top: number;
  bottom: number;
}

/** 放在锚点下面，放不下就放上面，左右不出窗口。元素要是 position: fixed。 */
export function place(node: HTMLElement, anchor: Anchor) {
  function update(a: Anchor) {
    const left = Math.max(8, Math.min(a.left, innerWidth - node.offsetWidth - 8));
    let top = a.bottom + 8;
    if (top + node.offsetHeight > innerHeight - 8) top = a.top - node.offsetHeight - 8;
    node.style.left = `${left}px`;
    node.style.top = `${Math.max(8, top)}px`;
  }
  update(anchor);
  return { update };
}
