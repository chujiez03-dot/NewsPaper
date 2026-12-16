import assert from "node:assert/strict";
import { test } from "node:test";
import { box, clampScale, hitTest, locate, scrollAfterZoom } from "./original.ts";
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
