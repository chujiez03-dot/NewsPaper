import assert from "node:assert/strict";
import { test } from "node:test";
import {
  actionLabel,
  afterNote,
  blocker,
  exportByDefault,
  exportState,
  failureText,
  mineLine,
  REMOVE_NOTE,
  readLine,
  shouldExport,
} from "./deleteIssue.ts";
import type { DeleteInfo } from "./types.ts";

const info = (over: Partial<DeleteInfo> = {}): DeleteInfo => ({
  read: 3,
  total: 40,
  highlights: 5,
  notes: 2,
  bookmarks: 1,
  words: 4,
  has_marks: true,
  exported: false,
  export_ready: true,
  export_folder: "D:/笔记",
  ...over,
});

test("有笔记且没导出：默认勾选先导出", () => {
  assert.equal(exportState(info()), "todo");
  assert.equal(exportByDefault(info()), true);
});

test("有笔记但上次导出后没改动：显示已导出，默认不勾选", () => {
  assert.equal(exportState(info({ exported: true })), "done");
  assert.equal(exportByDefault(info({ exported: true })), false);
});

test("没有划线和笔记：没有导出选项，也不会传导出", () => {
  const none = info({ has_marks: false, highlights: 0, notes: 0, exported: true });
  assert.equal(exportState(none), "none");
  assert.equal(exportByDefault(none), false);
  assert.equal(shouldExport(none, true), false);
  assert.equal(blocker(none, true, false), null, "没有可导出的，不会被导出文件夹挡住");
});

test("要导出但没有导出文件夹：不能删，并说明原因", () => {
  const no = info({ export_ready: false, export_folder: null });
  assert.match(blocker(no, true, false) ?? "", /选择导出文件夹/);
  assert.equal(blocker(no, false, false), null, "不勾选导出就不受限制");
  assert.equal(blocker(info(), true, false), null);
  assert.ok(blocker(info(), true, true), "处理中不能再点");
});

test("勾选导出且有笔记才传导出", () => {
  assert.equal(shouldExport(info(), true), true);
  assert.equal(shouldExport(info(), false), false);
});

test("统计文案：已读篇数、未读提醒和各项数量", () => {
  assert.equal(readLine(info()), "已读 3 / 40 篇。还有 37 篇没读。");
  assert.equal(readLine(info({ read: 40 })), "已读 40 / 40 篇。");
  assert.equal(mineLine(info()), "你在这一期留下的：划线 5 条，笔记 2 条，书签 1 个，生词 4 个。");
});

test("两种删除方式的按钮文字", () => {
  assert.equal(actionLabel("remove"), "移出书架");
  assert.equal(actionLabel("erase"), "彻底删除");
});

test("只有没删干净时才多说一句", () => {
  assert.equal(afterNote({ removal: "trashed", exported: null }, "remove"), null);
  assert.equal(afterNote({ removal: "erased", exported: null }, "erase"), null);
  assert.match(afterNote({ removal: "kept_in_trash", exported: null }, "erase") ?? "", /回收站/);
});

test("导出失败的提示原样给用户，并且写明没有删除", () => {
  const text = failureText(new Error("导出失败，没有删除任何内容：导出文件夹不存在"));
  assert.match(text, /^导出失败，没有删除任何内容/);
  assert.equal(failureText("导出失败，没有删除任何内容：x"), "导出失败，没有删除任何内容：x");
});

test("仅从书架移除的说明写明收藏、标签、阅读进度会立即删除", () => {
  assert.match(REMOVE_NOTE, /收藏、标签、阅读进度会立即删除/);
  assert.match(REMOVE_NOTE, /恢复文件夹也找不回/);
});
