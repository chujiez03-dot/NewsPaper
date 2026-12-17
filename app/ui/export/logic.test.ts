import assert from "node:assert/strict";
import { test } from "node:test";
import { shortPath, summary } from "./logic.ts";
import type { ExportReport } from "./types.ts";

const base: ExportReport = {
  created: 0, updated: 0, unchanged: 0, emptied: 0, annotations: 0, words: 0, collections: 0, skipped: [],
};

test("summary of a normal run", () => {
  assert.equal(
    summary({ ...base, created: 2, updated: 1, unchanged: 4, annotations: 23 }),
    "新建 2 个文件，更新 1 个，4 个没有变化（共 23 条标注）",
  );
});

test("summary says so when nothing was exported", () => {
  assert.equal(summary(base), "没有可导出的标注（共 0 条标注）");
});

test("summary mentions skipped and emptied files", () => {
  const text = summary({ ...base, emptied: 1, skipped: [{ path: "a.md", reason: "x" }] });
  assert.match(text, /已全部删除/);
  assert.match(text, /有 1 个文件没有写入/);
});

test("long paths keep their tail", () => {
  assert.equal(shortPath("D:\\a"), "D:\\a");
  const long = `D:\\${"很长".repeat(40)}\\读报笔记`;
  const short = shortPath(long, 20);
  assert.equal(short.length, 20);
  assert.ok(short.startsWith("…") && short.endsWith("读报笔记"));
});

test("summary mentions the vocabulary and collections", () => {
  const text = summary({ ...base, created: 3, words: 12, collections: 2, annotations: 5 });
  assert.equal(text, "新建 3 个文件，生词本 12 个词，2 个主题本（共 5 条标注）");
});

import { autoLine } from "./logic.ts";

test("auto export line shows failure or summary", () => {
  assert.match(autoLine({ at: "2030-01-01T08:00:00Z", report: null, error: "磁盘已满" }), /失败：磁盘已满/);
  const ok = autoLine({ at: "2030-01-01T08:00:00Z", report: { ...base, updated: 1, annotations: 3 }, error: null });
  assert.match(ok, /更新 1 个（共 3 条标注）/);
  assert.match(autoLine({ at: "坏时间", report: null, error: "x" }), /坏时间/);
});
