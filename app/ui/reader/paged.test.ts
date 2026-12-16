import assert from "node:assert/strict";
import { test } from "node:test";
import { covers, pagedFraction, pageCount, pageOf, pidOnPage } from "./paged.ts";

test("页号和总页数", () => {
  assert.equal(pageOf(0, 600), 0);
  assert.equal(pageOf(639.5, 600), 1);
  assert.equal(pageOf(1280, 600), 2);
  assert.equal(pageCount(600, 600), 1);
  assert.equal(pageCount(1880, 600), 3);
});

test("当前段落", () => {
  const spans = [
    { pid: "p1", first: 0, last: 1 },
    { pid: "p2", first: 1, last: 3 },
  ];
  assert.equal(pidOnPage(spans, 1), "p2");
  assert.equal(pidOnPage(spans, 3), "p2");
  assert.equal(pidOnPage(spans, 4), "p2");
  assert.equal(pidOnPage([], 0), null);
  assert.ok(covers(spans[0], 1) && !covers(spans[0], 2));
});

test("进度", () => {
  assert.equal(pagedFraction(0, 1), 1);
  assert.equal(pagedFraction(0, 5), 0);
  assert.equal(pagedFraction(4, 5), 1);
});
