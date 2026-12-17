// 选区 → 标注位置、判断标注是否还对得上、点击命中。全部是纯函数。

import type { Paragraph, SourceRegion } from "../reader/types.ts";
import { codePointLength, slice, toCodePoint, toUtf16 } from "./offsets.ts";
import type { Color, RangeTarget } from "./types.ts";

/** 段落里的一个位置，偏移是 DOM 给的 UTF-16 下标。 */
export interface Point {
  pid: string;
  utf16: number;
}

/** 对上了号的一段：段落序号和码点偏移。 */
export interface Span {
  start: number;
  startOffset: number;
  end: number;
  endOffset: number;
}

/** 某一段里要涂的部分，UTF-16 下标。 */
export interface Segment {
  pid: string;
  from: number;
  to: number;
}

const CONTEXT = 30;

/** 和 crates/library 的重新定位一致：连续空白和段落边界算一个空格。 */
const normalize = (s: string) => s.replace(/\s+/g, " ").trim();

function quoteOf(paragraphs: Paragraph[], s: Span): string {
  const parts: string[] = [];
  for (let i = s.start; i <= s.end; i++) {
    const text = paragraphs[i].text;
    parts.push(
      slice(text, i === s.start ? s.startOffset : 0, i === s.end ? s.endOffset : undefined),
    );
  }
  return parts.join("\n");
}

/** 去掉两头的空白和空段；什么都不剩返回 null。 */
function trim(paragraphs: Paragraph[], s: Span): Span | null {
  let { start, startOffset, end, endOffset } = s;
  const chars = (i: number) => Array.from(paragraphs[i].text);
  const blank = (c: string) => /\s/.test(c);

  let text = chars(start);
  while (start < end || startOffset < endOffset) {
    if (startOffset >= text.length) {
      if (start === end) break;
      text = chars(++start);
      startOffset = 0;
    } else if (blank(text[startOffset])) startOffset++;
    else break;
  }
  text = chars(end);
  while (start < end || startOffset < endOffset) {
    if (endOffset <= 0) {
      if (start === end) break;
      text = chars(--end);
      endOffset = text.length;
    } else if (blank(text[endOffset - 1])) endOffset--;
    else break;
  }
  return start === end && startOffset >= endOffset ? null : { start, startOffset, end, endOffset };
}

/** `from` 必须在 `to` 之前（DOM 的 Range 本来就是这样）。 */
export function makeTarget(paragraphs: Paragraph[], from: Point, to: Point): RangeTarget | null {
  const start = paragraphs.findIndex((p) => p.id === from.pid);
  const end = paragraphs.findIndex((p) => p.id === to.pid);
  if (start < 0 || end < start) return null;
  const span = trim(paragraphs, {
    start,
    startOffset: toCodePoint(paragraphs[start].text, from.utf16),
    end,
    endOffset: toCodePoint(paragraphs[end].text, to.utf16, true),
  });
  if (!span) return null;

  // 前后文可以跨段，段落之间当一个空格
  let before = slice(paragraphs[span.start].text, 0, span.startOffset);
  for (let i = span.start - 1; i >= 0 && codePointLength(before) < CONTEXT; i--) {
    before = `${paragraphs[i].text} ${before}`;
  }
  let after = slice(paragraphs[span.end].text, span.endOffset);
  for (let i = span.end + 1; i < paragraphs.length && codePointLength(after) < CONTEXT; i++) {
    after = `${after} ${paragraphs[i].text}`;
  }

  return {
    scope: "range",
    start: { paragraph_id: paragraphs[span.start].id, offset: span.startOffset },
    end: { paragraph_id: paragraphs[span.end].id, offset: span.endOffset },
    quote: quoteOf(paragraphs, span),
    prefix: Array.from(before).slice(-CONTEXT).join(""),
    suffix: Array.from(after).slice(0, CONTEXT).join(""),
    anchored: true,
  };
}

/**
 * 标注在现在的正文里的位置。重新识别时找不到原文（anchored=false），
 * 或者位置上的文字和原文片段对不上（比如删掉一期又重新导入），返回 null = 已失效。
 */
export function resolve(target: RangeTarget, paragraphs: Paragraph[]): Span | null {
  if (!target.anchored) return null;
  const start = paragraphs.findIndex((p) => p.id === target.start.paragraph_id);
  const end = paragraphs.findIndex((p) => p.id === target.end.paragraph_id);
  if (start < 0 || end < start) return null;
  const span = { start, startOffset: target.start.offset, end, endOffset: target.end.offset };
  if (span.startOffset > codePointLength(paragraphs[start].text)) return null;
  if (span.endOffset > codePointLength(paragraphs[end].text)) return null;
  if (start === end && span.startOffset >= span.endOffset) return null;
  return normalize(quoteOf(paragraphs, span)) === normalize(target.quote) ? span : null;
}

export function segments(span: Span, paragraphs: Paragraph[]): Segment[] {
  const out: Segment[] = [];
  for (let i = span.start; i <= span.end; i++) {
    const { id, text } = paragraphs[i];
    const from = i === span.start ? toUtf16(text, span.startOffset) : 0;
    const to = i === span.end ? toUtf16(text, span.endOffset) : text.length;
    if (to > from) out.push({ pid: id, from, to });
  }
  return out;
}

export const sameSpan = (a: Span, b: Span) =>
  a.start === b.start &&
  a.startOffset === b.startOffset &&
  a.end === b.end &&
  a.endOffset === b.endOffset;

type Edge = [paragraph: number, offset: number];
const before = (a: Edge, b: Edge) => a[0] - b[0] || a[1] - b[1];

/**
 * 和这段文字有重叠的标注（只是首尾相接不算），以及合在一起后的范围。
 * 扩大后又碰到的也算进来，这样结果里不会再有叠着的。
 */
export function absorb<T extends { span: Span }>(span: Span, items: T[]): { span: Span; hit: T[] } {
  let from: Edge = [span.start, span.startOffset];
  let to: Edge = [span.end, span.endOffset];
  const hit = new Set<T>();
  for (let grew = true; grew; ) {
    grew = false;
    for (const item of items) {
      const a: Edge = [item.span.start, item.span.startOffset];
      const b: Edge = [item.span.end, item.span.endOffset];
      if (hit.has(item) || before(a, to) >= 0 || before(from, b) >= 0) continue;
      hit.add(item);
      grew = true;
      if (before(a, from) < 0) from = a;
      if (before(b, to) > 0) to = b;
    }
  }
  return {
    span: { start: from[0], startOffset: from[1], end: to[0], endOffset: to[1] },
    hit: items.filter((i) => hit.has(i)),
  };
}

/** 对上号的范围重新生成标注位置。 */
export function targetOf(paragraphs: Paragraph[], s: Span): RangeTarget | null {
  const point = (i: number, offset: number): Point => ({
    pid: paragraphs[i].id,
    utf16: toUtf16(paragraphs[i].text, offset),
  });
  return makeTarget(paragraphs, point(s.start, s.startOffset), point(s.end, s.endOffset));
}

/** 盖住某个插入点的标注，短的在前（叠在一起时点到最里面那条）。 */
export function hits<T extends { segments: Segment[] }>(items: T[], at: Point): T[] {
  const size = (t: T) => t.segments.reduce((n, s) => n + s.to - s.from, 0);
  return items
    .filter((t) =>
      t.segments.some((s) => s.pid === at.pid && at.utf16 >= s.from && at.utf16 <= s.to),
    )
    .sort((a, b) => size(a) - size(b));
}

export const colorForKey = (colors: Color[], key: string): Color | undefined =>
  /^[1-9]$/.test(key) ? colors.find((c) => c.hotkey === Number(key)) : undefined;

/** 出处里的原版区域：涉及到的段落的区域合在一起。 */
export function regionsOf(
  paragraphs: (Paragraph & { regions?: SourceRegion[] })[],
  target: RangeTarget,
): SourceRegion[] {
  const start = paragraphs.findIndex((p) => p.id === target.start.paragraph_id);
  const end = paragraphs.findIndex((p) => p.id === target.end.paragraph_id);
  const seen = new Map<string, SourceRegion>();
  for (const p of paragraphs.slice(start, end + 1)) {
    for (const r of p.regions ?? []) seen.set(JSON.stringify(r), r);
  }
  return [...seen.values()];
}
