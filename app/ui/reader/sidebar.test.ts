import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULTS, fromStored, KEYS } from "./settings.ts";
import { groupLabel, NO_SECTION, sidebarRows, sidebarShown, splitTight, stepRow } from "./sidebar.ts";
import type { ArticleEntry, TocSection } from "./types.ts";

const section = (name: string, ...ids: number[]): TocSection => ({
  name,
  articles: ids.map((id) => ({ id }) as ArticleEntry),
});
const sections = [section("World", 1, 2), section("Sports", 3)];

test("按栏目分组，收起的栏目只留标题行", () => {
  const ids = (closed: string[]) => sidebarRows(sections, new Set(closed)).map((r) => r.id);
  assert.deepEqual(ids([]), ["g:World", "a1", "a2", "g:Sports", "a3"]);
  assert.deepEqual(ids(["World"]), ["g:World", "g:Sports", "a3"]);
});

test("上下键移动，到头停住", () => {
  const rows = sidebarRows(sections, new Set(["World"]));
  assert.equal(stepRow(rows, "g:Sports", 1), "a3");
  assert.equal(stepRow(rows, "a3", 1), "a3");
  assert.equal(stepRow(rows, "g:World", -1), "g:World");
  assert.equal(stepRow(rows, "a1", 1), "g:World");
  assert.equal(stepRow([], "a1", 1), null);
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

test("没有版面名的分组显示为「未分版」", () => {
  assert.equal(groupLabel(""), NO_SECTION);
  assert.equal(groupLabel("  "), NO_SECTION);
  assert.equal(groupLabel("World"), "World");
});
