import assert from "node:assert/strict";
import { test } from "node:test";
import { fromStored, KEYS } from "./settings.ts";
import { dayName, shelfRows, splitShelf } from "./shelf.ts";
import type { IssueView } from "./types.ts";

const issues = (...dates: string[]) =>
  dates.map((date, i) => ({ id: i + 1, date, weekend: false }) as IssueView);
const ids = (rows: { id: string }[]) => rows.map((r) => r.id);

test("日期最近的一期单独取出，其余倒序", () => {
  const { latest, rest } = splitShelf(issues("2029-12-31", "2030-01-12", "2030-01-02"));
  assert.equal(latest?.date, "2030-01-12");
  assert.deepEqual(rest.map((i) => i.date), ["2030-01-02", "2029-12-31"]);
  assert.equal(splitShelf([]).latest, null);
});

const rest = splitShelf(issues("2030-02-09", "2030-02-02", "2030-02-02", "2030-01-31", "2029-12-31", "2030-02-11")).rest;

test("默认只展开最近一个月，收起的组没有内容行", () => {
  assert.deepEqual(ids(shelfRows(rest, {})), [
    "2030", "2030-02", "2030-02-09", "i1", "2030-02-02", "i3", "i2", "2030-01", "2029",
  ]);
});

test("手动展开和收起优先", () => {
  assert.deepEqual(ids(shelfRows(rest, { "2030": false, "2029": true })), ["2030", "2029", "2029-12"]);
  const rows = shelfRows(rest, { "2030-02": false, "2030-01": true });
  assert.deepEqual(ids(rows), ["2030", "2030-02", "2030-01", "2030-01-31", "i4", "2029"]);
});

test("周末版只占一条，按主日期归组", () => {
  const weekend = [{ id: 1, date: "2030-03-02", weekend: true } as IssueView];
  assert.equal(shelfRows(weekend, {}).filter((r) => r.type === "issue").length, 1);
  assert.equal(dayName("2030-03-02"), "3月2日 周六");
});

test("记住的折叠状态：不合法的值丢掉", () => {
  assert.deepEqual(fromStored({ [KEYS.shelfOpen]: { "2030": false, x: 1 } }).shelfOpen, { "2030": false });
  assert.deepEqual(fromStored({ [KEYS.shelfOpen]: "no" }).shelfOpen, {});
});
