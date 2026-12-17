import assert from "node:assert/strict";
import { test } from "node:test";
import { box, clampScale, hitTest, locate, regionNotice, scrollAfterZoom, selectionRect } from "./original.ts";
import type { ArticleRegions, SourceRegion } from "./types.ts";

const at = (page_label: string, x: number, y: number, width = 100, height = 100): SourceRegion => ({
  page_label,
  rect: { x, y, width, height },
});

// 文章 1 从 A1 跳到 A6；文章 2 在 A1 上，整篇区域和文章 1 重叠
const index: ArticleRegions[] = [
  {
    article_id: 1,
    regions: [at("A1", 0, 0, 400, 400), at("A6", 0, 0)],
    paragraphs: [
      { pid: "p1", regions: [] },
      { pid: "p2", regions: [at("A1", 0, 100)] },
      { pid: "p3", regions: [at("A6", 0, 0)] },
    ],
  },
  {
    article_id: 2,
    regions: [at("A1", 200, 200, 100, 100)],
    paragraphs: [{ pid: "p1", regions: [at("A1", 200, 250, 100, 50)] }],
  },
];

test("点击命中：段落优先，重叠取小的区域", () => {
  assert.deepEqual(hitTest(index, "A1", 50, 150), { articleId: 1, pid: "p2" });
  assert.deepEqual(hitTest(index, "A1", 250, 270), { articleId: 2, pid: "p1" });
  assert.deepEqual(hitTest(index, "A1", 250, 210), { articleId: 2, pid: null });
  assert.deepEqual(hitTest(index, "A6", 10, 10), { articleId: 1, pid: "p3" });
  assert.equal(hitTest(index, "A2", 10, 10), null);
});

test("定位跟着段落走，跨版文章翻到续版", () => {
  assert.equal(locate(index, 1, "p3").label, "A6");
  assert.equal(locate(index, 1, "p2").label, "A1");
  assert.equal(locate(index, 1, null).label, "A1");
  assert.deepEqual(locate(index, 1, "p1"), { label: "A1", regions: [] });
  assert.deepEqual(locate(index, 9, "p1"), { label: null, regions: [] });
});

test("pt 换算到页面图百分比", () => {
  // 72×36 pt = 150×75 px
  assert.deepEqual(box({ x: 72, y: 36, width: 72, height: 36 }, 1500, 750), {
    left: 10,
    top: 10,
    width: 10,
    height: 10,
  });
});

test("缩放范围和指针锚点", () => {
  assert.equal(clampScale(10), 3);
  assert.equal(clampScale(0.01), 0.2);
  assert.equal(scrollAfterZoom(100, 50, 2), 250);
});

test("框选换算：屏幕像素 → 页面 pt，裁到图片内", () => {
  // 图片 1500×1000 px 显示成 750 px 宽（缩小一半）；150 dpi 下 1 pt = 150/72 px
  const sheet = { left: 100, top: 50, width: 750, height: 500 };
  const r = selectionRect({ x: 200, y: 150 }, { x: 100, y: 50 }, sheet, 1500, 1000)!;
  // 屏幕 100 px = 图片 200 px = 96 pt；起点在图片左上角
  assert.ok(Math.abs(r.x) < 1e-9 && Math.abs(r.y) < 1e-9);
  assert.ok(Math.abs(r.width - 96) < 1e-9 && Math.abs(r.height - 96) < 1e-9);
  // 拖出图片外只算图片内：图片宽 1500 px = 720 pt
  const out = selectionRect({ x: 700, y: 100 }, { x: 5000, y: 200 }, sheet, 1500, 1000)!;
  assert.ok(Math.abs(out.x + out.width - 720) < 1e-9);
});

test("框选太小当作手滑", () => {
  const sheet = { left: 0, top: 0, width: 1500, height: 1000 };
  assert.equal(selectionRect({ x: 10, y: 10 }, { x: 14, y: 300 }, sheet, 1500, 1000), null);
});

test("取不到文字时给人话", () => {
  assert.equal(regionNotice("text"), null);
  assert.equal(regionNotice("empty"), "这个区域没有可取的文字，可能是图片");
  assert.equal(regionNotice("garbled"), "这个区域没有可取的文字，可能是图片");
  const none = regionNotice("ocr_unavailable")!;
  assert.match(none, /英语/);
  assert.doesNotMatch(none, /Error|panic|0x/i);
});
