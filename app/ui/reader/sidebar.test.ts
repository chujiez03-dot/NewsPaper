import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULTS, fromStored, KEYS } from "./settings.ts";
import { sidebarRows, sidebarShown, splitTight } from "./sidebar.ts";
import type { ArticleEntry, TocSection } from "./types.ts";

const section = (...labels: string[]): TocSection => ({
  name: "s",
  articles: labels.map((page_label, i) => ({ id: i, page_label }) as ArticleEntry),
});

test("按版面字母分组，保持目录顺序", () => {
  const rows = sidebarRows([section("A1", "B2", "A3", "")]);
  assert.deepEqual(
    rows.map((r) => (r.type === "group" ? r.name : r.article.page_label)),
    ["A 版", "A1", "A3", "B 版", "B2", "其他", ""],
  );
});

test("默认宽屏展开、窄屏收起，记住的选择优先", () => {
  assert.equal(sidebarShown(null, 1188, false, false), true);
  assert.equal(sidebarShown(null, 1093, false, false), false);
  assert.equal(sidebarShown(true, 800, false, false), true);
  assert.equal(sidebarShown(false, 1900, false, false), false);
});

test("分屏放不下时目录让位，临时打开除外", () => {
  assert.equal(splitTight(true, 1100), true);
  assert.equal(splitTight(true, 1200), false);
  assert.equal(splitTight(true, 800), false);
  assert.equal(sidebarShown(true, 1100, true, false), false);
  assert.equal(sidebarShown(false, 1100, true, true), true);
});

test("收起状态的读取", () => {
  assert.equal(DEFAULTS.tocOpen, null);
  assert.equal(fromStored({}).tocOpen, null);
  assert.equal(fromStored({ [KEYS.tocOpen]: false }).tocOpen, false);
});
