import assert from "node:assert/strict";
import { test } from "node:test";
import type { Paragraph } from "../reader/types.ts";
import { codePointLength, slice, toCodePoint, toUtf16 } from "./offsets.ts";
import {
  absorb,
  colorForKey,
  hits,
  makeTarget,
  resolve,
  sameSpan,
  segments,
  targetOf,
} from "./range.ts";

const paragraphs = (...texts: string[]): Paragraph[] =>
  texts.map((text, i) => ({ id: `p${i + 1}`, kind: "body", text }));

// 全部是编造的文字。表情、组合表情、数学字母和扩展区汉字在 UTF-16 里都占多个单元
const EMOJI = "Tide 🌊 tables: 👩‍🔬 measured 𝔸 and 𠮷 today.";
const at = (text: string, part: string) => text.indexOf(part);

test("码点和 UTF-16 下标互相换算", () => {
  assert.equal(codePointLength("a🌊b"), 3);
  assert.equal(codePointLength("👩‍🔬"), 3); // 两个表情加一个连接符
  assert.equal(toCodePoint("a🌊b", 3), 2);
  assert.equal(toUtf16("a🌊b", 2), 3);
  // 落在代理对中间
  assert.equal(toCodePoint("a🌊b", 2), 1);
  assert.equal(toCodePoint("a🌊b", 2, true), 2);
  assert.equal(slice("a🌊b𝔸c", 1, 4), "🌊b𝔸");
  for (let i = 0; i <= codePointLength(EMOJI); i++) {
    assert.equal(toCodePoint(EMOJI, toUtf16(EMOJI, i)), i);
  }
});

test("带表情的段落按码点记偏移", () => {
  const ps = paragraphs(EMOJI);
  const from = at(EMOJI, "measured");
  const to = at(EMOJI, " today");
  const t = makeTarget(ps, { pid: "p1", utf16: from }, { pid: "p1", utf16: to })!;
  assert.equal(t.quote, "measured 𝔸 and 𠮷");
  assert.equal(t.start.offset, Array.from(EMOJI.slice(0, from)).length);
  assert.equal(t.end.offset, t.start.offset + Array.from(t.quote).length);
  assert.ok(t.start.offset < from);
  assert.equal(t.prefix, EMOJI.slice(0, from));
  assert.equal(t.suffix, " today.");

  const span = resolve(t, ps)!;
  assert.deepEqual(segments(span, ps), [{ pid: "p1", from, to }]);
});

test("跨段：quote 用换行连接，前后文跨段凑够 30 个码点", () => {
  const ps = paragraphs("Alpha 🌊 beta gamma.", "Middle one.", "Delta epsilon zeta eta theta.");
  const t = makeTarget(ps, { pid: "p1", utf16: 9 }, { pid: "p3", utf16: 13 })!;
  assert.equal(t.quote, "beta gamma.\nMiddle one.\nDelta epsilon");
  assert.deepEqual(t.start, { paragraph_id: "p1", offset: 8 });
  assert.deepEqual(t.end, { paragraph_id: "p3", offset: 13 });
  const span = resolve(t, ps)!;
  assert.deepEqual(
    segments(span, ps).map((s) => s.pid),
    ["p1", "p2", "p3"],
  );
  const later = makeTarget(ps, { pid: "p3", utf16: 0 }, { pid: "p3", utf16: 5 })!;
  assert.equal(Array.from(later.prefix).length, 30);
  assert.ok(later.prefix.endsWith("gamma. Middle one. "));
});

test("两头的空白和只碰到边的段落会去掉", () => {
  const ps = paragraphs("First part. ", "  Second part.", "Third.");
  const t = makeTarget(ps, { pid: "p1", utf16: 11 }, { pid: "p3", utf16: 0 })!;
  assert.deepEqual(t.start, { paragraph_id: "p2", offset: 2 });
  assert.deepEqual(t.end, { paragraph_id: "p2", offset: 14 });
  assert.equal(t.quote, "Second part.");
  assert.equal(makeTarget(ps, { pid: "p1", utf16: 5 }, { pid: "p1", utf16: 6 }), null);
  assert.equal(makeTarget(ps, { pid: "p1", utf16: 3 }, { pid: "p1", utf16: 3 }), null);
});

test("对不上的标注算已失效", () => {
  const ps = paragraphs("The quiet ferry left early this morning.");
  const t = makeTarget(ps, { pid: "p1", utf16: 4 }, { pid: "p1", utf16: 15 })!;
  assert.ok(resolve(t, ps));
  assert.equal(resolve({ ...t, anchored: false }, ps), null);
  assert.equal(resolve(t, paragraphs("A different paragraph sits here now.")), null);
  assert.equal(resolve(t, paragraphs("short")), null);
  assert.equal(resolve(t, []), null);
  // 只有空白不同不算失效
  assert.ok(resolve({ ...t, quote: "quiet\nferry" }, ps));
});

test("点到叠在一起的标注时最短的在前", () => {
  const items = [
    { id: "long", segments: [{ pid: "p1", from: 0, to: 20 }] },
    { id: "short", segments: [{ pid: "p1", from: 5, to: 9 }] },
    { id: "other", segments: [{ pid: "p2", from: 0, to: 20 }] },
  ];
  assert.deepEqual(
    hits(items, { pid: "p1", utf16: 6 }).map((i) => i.id),
    ["short", "long"],
  );
  assert.deepEqual(hits(items, { pid: "p1", utf16: 30 }), []);
  const span = { start: 0, startOffset: 1, end: 0, endOffset: 4 };
  assert.ok(sameSpan(span, { ...span }));
  assert.ok(!sameSpan(span, { ...span, endOffset: 5 }));
});

test("数字键找颜色", () => {
  const colors = [{ id: 7, name: "甲", hex: "#000000", style: "highlight" as const, hotkey: 2 }];
  assert.equal(colorForKey(colors, "2")?.id, 7);
  assert.equal(colorForKey(colors, "1"), undefined);
  assert.equal(colorForKey(colors, "a"), undefined);
});

test("重叠的标注合成一段，首尾相接不算重叠", () => {
  const ps = paragraphs("The 🌊 quiet ferry left early.", "It came back late.");
  const span = (start: number, startOffset: number, end: number, endOffset: number) => ({
    start,
    startOffset,
    end,
    endOffset,
  });
  const items = [
    { id: "a", span: span(0, 0, 0, 11) },
    { id: "b", span: span(0, 8, 0, 17) },
    { id: "c", span: span(1, 0, 1, 7) },
  ];
  const ids = (s: ReturnType<typeof span>) => absorb(s, items).hit.map((i) => i.id);

  // 完全落在里面：范围不变
  assert.deepEqual(absorb(span(1, 3, 1, 5), items), { span: items[2].span, hit: [items[2]] });
  // 只碰到 b，扩大后带上 a
  const chain = absorb(span(0, 14, 0, 22), items);
  assert.deepEqual(chain.hit.map((i) => i.id), ["a", "b"]);
  assert.deepEqual(chain.span, span(0, 0, 0, 22));
  // 跨段
  assert.deepEqual(ids(span(0, 20, 1, 2)), ["c"]);
  assert.deepEqual(ids(span(0, 17, 0, 22)), []);
  assert.deepEqual(ids(span(1, 7, 1, 12)), []);

  const t = targetOf(ps, chain.span)!;
  assert.equal(t.quote, "The 🌊 quiet ferry left");
  assert.deepEqual(resolve(t, ps), chain.span);
});
