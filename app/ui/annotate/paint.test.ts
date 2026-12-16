import assert from "node:assert/strict";
import { test } from "node:test";
import { highlightCss, rangesFor, textPoint, type NodeLike } from "./paint.ts";

const text = (value: string): NodeLike => ({ nodeType: 3, textContent: value, childNodes: [] });
const element = (...childNodes: NodeLike[]): NodeLike => ({
  nodeType: 1,
  textContent: childNodes.map((c) => c.textContent).join(""),
  childNodes,
});

class FakeRange {
  start: [unknown, number] | null = null;
  end: [unknown, number] | null = null;
  setStart(node: never, offset: number) {
    this.start = [node, offset];
  }
  setEnd(node: never, offset: number) {
    this.end = [node, offset];
  }
}

test("跨文本节点找位置", () => {
  const a = text("abc");
  const b = text("def");
  const el = element(a, text(""), b);
  assert.deepEqual(textPoint(el, 3), { node: b, offset: 0 });
  assert.deepEqual(textPoint(el, 3, true), { node: a, offset: 3 });
  assert.deepEqual(textPoint(el, 6, true), { node: b, offset: 3 });
  assert.equal(textPoint(el, 7, true), null);
});

test("段落卸载后跳过，重新出现时画到新节点上", () => {
  const segments = [
    { pid: "p1", from: 2, to: 5 },
    { pid: "p2", from: 0, to: 4 },
  ];
  const nodes = new Map<string, NodeLike>([
    ["p1", element(text("first paragraph"))],
    ["p2", element(text("second"))],
  ]);
  const paint = () => rangesFor(segments, (pid) => nodes.get(pid), () => new FakeRange());
  assert.equal(paint().length, 2);

  nodes.delete("p2");
  assert.equal(paint().length, 1);

  const fresh = text("second");
  nodes.set("p2", element(fresh));
  const ranges = paint();
  assert.equal(ranges.length, 2);
  assert.deepEqual(ranges[1].start, [fresh, 0]);
  assert.deepEqual(ranges[1].end, [fresh, 4]);
});

test("颜色值不合法时不会写进样式", () => {
  const css = highlightCss([
    { id: 1, name: "甲", hex: "red} body{display:none", style: "highlight", hotkey: 1 },
    { id: 2, name: "乙", hex: "#9b72c0", style: "wavy", hotkey: null },
  ]);
  assert.ok(!css.includes("display:none"));
  assert.ok(css.includes("::highlight(dub-c2) { text-decoration: underline wavy #9b72c0 2px }"));
});
