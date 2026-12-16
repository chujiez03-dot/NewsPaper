import assert from "node:assert/strict";
import { test } from "node:test";
import { anchorOf, fractionOf, nextArticle, resumePid, visiblePages } from "./progress.ts";
import {
  clampFont,
  clampZoom,
  DEFAULTS,
  fromStored,
  isNight,
  issueOverride,
  shownTheme,
  toggleNight,
  withTheme,
} from "./settings.ts";
import type { PageSummary, TocSection } from "./types.ts";
import { offsetsOf, visibleRange } from "./virtual.ts";

test("缩放和字号限制在范围内", () => {
  assert.equal(DEFAULTS.zoom, 1.15);
  assert.equal(DEFAULTS.fontSize, 22);
  assert.equal(clampZoom(0.1), 0.8);
  assert.equal(clampZoom(9), 2.5);
  assert.equal(clampZoom(1.15 + 0.1), 1.25);
  assert.equal(clampFont(100), 40);
  assert.equal(clampFont(2), 14);
});

test("设置缺项或不合法时用默认值", () => {
  assert.deepEqual(fromStored({}), DEFAULTS);
  const s = fromStored({ "ui.zoom": "big", "ui.theme": "pink", "reader.font_size": 30 });
  assert.equal(s.zoom, 1.15);
  assert.equal(s.theme, "light");
  assert.equal(s.fontSize, 30);
});

test("夜间模式切回原来的浅色主题", () => {
  const night = toggleNight(withTheme(DEFAULTS, "sepia"));
  assert.equal(night.theme, "dark");
  assert.equal(toggleNight(night).theme, "sepia");
  assert.equal(toggleNight(withTheme(night, "black")).theme, "sepia");
});

test("虚拟列表只取可见区间", () => {
  const offsets = offsetsOf(new Array(1000).fill(100));
  assert.equal(offsets.at(-1), 100_000);
  assert.deepEqual(visibleRange(offsets, 0, 300, 0), [0, 4]);
  assert.deepEqual(visibleRange(offsets, 50_000, 300, 0), [500, 504]);
  assert.deepEqual(visibleRange(offsets, 999_999, 300, 0), [999, 1000]);
  assert.deepEqual(visibleRange(offsetsOf([]), 0, 300), [0, 0]);
});

test("阅读位置", () => {
  const boxes = [
    { pid: "p1", top: -300, bottom: -100 },
    { pid: "p2", top: -80, bottom: 120 },
  ];
  assert.deepEqual(anchorOf(boxes, 500), { pid: "p2", offset: -80 });
  assert.equal(anchorOf(boxes, 0), null);
  assert.equal(fractionOf(0, 500, 800), 1);
  assert.equal(fractionOf(100, 1000, 600), 0.25);
  assert.equal(resumePid({ pid: "p3", fraction: 0.4, finished: false }), "p3");
  assert.equal(resumePid({ pid: "p9", fraction: 1, finished: true }), null);
  assert.equal(resumePid(null), null);
});

test("下一篇跨版块", () => {
  const sections = [
    { name: "a", articles: [{ id: 1 }] },
    { name: "b", articles: [{ id: 2 }] },
  ] as TocSection[];
  assert.equal(nextArticle(sections, 1)?.id, 2);
  assert.equal(nextArticle(sections, 2), null);
});

test("广告页默认不列出，打开后一页不少", () => {
  const pages = [{ kind: "news" }, { kind: "ad" }, { kind: "data" }] as PageSummary[];
  assert.equal(visiblePages(pages, false).length, 2);
  assert.equal(visiblePages(pages, true).length, 3);
});

test("排版项逐项回落默认值", () => {
  const s = fromStored({ "reader.line_height": 9, "reader.font": "comic", "ui.night_from": 30 });
  assert.equal(s.lineHeight, 2.2);
  assert.equal(s.font, "serif");
  assert.equal(s.nightFrom, 19);
  assert.equal(s.animations, null);
});

test("单期设置只包含改过的排版项", () => {
  assert.deepEqual(issueOverride({ "reader.margin": "wide", "ui.zoom": 2 }), { margin: "wide" });
});

test("深色时段可以跨午夜", () => {
  assert.ok(isNight(23, 19, 7));
  assert.ok(isNight(6, 19, 7));
  assert.ok(!isNight(7, 19, 7));
  assert.ok(!isNight(12, 12, 12));
});

test("跟随系统和按时间用各自记住的主题", () => {
  const base = { ...DEFAULTS, dayTheme: "sepia" as const, nightTheme: "black" as const };
  assert.equal(shownTheme({ ...base, themeMode: "system" }, 12, true), "black");
  assert.equal(shownTheme({ ...base, themeMode: "time" }, 12, true), "sepia");
  assert.equal(toggleNight({ ...base, themeMode: "system" }, "black").themeMode, "manual");
});
