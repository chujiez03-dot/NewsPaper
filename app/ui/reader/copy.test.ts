import assert from "node:assert/strict";
import { test } from "node:test";
import { copyText } from "./copy.ts";

test("默认只复制原文", () => {
  assert.equal(copyText("A made-up sentence.", null), "A made-up sentence.");
});

test("附出处：报名、日期、版次、标题", () => {
  const source = { paper: "示例日报", date: "2030-01-01", page: "A1", title: "A Title" };
  assert.equal(copyText("Text.", source), 'Text.\n\n—— 示例日报, 2030-01-01, A1, "A Title"');
});
