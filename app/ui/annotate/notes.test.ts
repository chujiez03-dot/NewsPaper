import assert from "node:assert/strict";
import { mock, test } from "node:test";
import { autosaver, AUTOSAVE_MS, type SaveState } from "./autosave.ts";
import { cleanTags, newNote, noteColor, noteSession } from "./notes.ts";
import type { Annotation } from "./types.ts";

// 全部是编造的内容
const article = {
  slug: "A1-made-up",
  issue_date: "2030-01-01",
  page_label: "A1",
  section: "Test",
  title: "A Made-Up Title",
  subtitle: null,
  authors: ["Nobody"],
} as Parameters<typeof newNote>[1];
const issue = { paper: "示例日报", volume: null, number: null };

function fakeStore() {
  const saved: Annotation[] = [];
  const removed: string[] = [];
  return {
    saved,
    removed,
    store: {
      save: async (a: Annotation) => void saved.push(a),
      remove: async (id: string) => void removed.push(id),
    },
  };
}

const settle = () => new Promise((resolve) => setImmediate(resolve));

test("标签去空白、去 #、不分大小写去重", () => {
  assert.deepEqual(cleanTags([" #潮汐 ", "Tide", "tide", "", "##", "潮汐"]), ["潮汐", "Tide"]);
});

test("写笔记归到「笔记」类型，没有才用备用的", () => {
  const color = (id: number, name: string) =>
    ({ id, name, hex: "#000000", style: "underline", hotkey: null }) as const;
  const last = color(3, "例子");
  assert.equal(noteColor([last, color(6, "笔记")], last)?.id, 6);
  assert.equal(noteColor([last], last)?.id, 3);
});

test("整期笔记的出处不带文章信息", () => {
  const whole = newNote("issue", article, issue, 30);
  assert.equal(whole.source.article_slug, null);
  assert.equal(whole.source.title, null);
  assert.deepEqual(whole.source.authors, []);
  assert.equal(whole.color, null);
  const one = newNote("article", article, issue, 30);
  assert.equal(one.source.article_slug, "A1-made-up");
  assert.equal(one.reading_seconds, 30);
});

test("空的新笔记不落库，清空后关闭会删掉", async () => {
  const { saved, removed, store } = fakeStore();
  const s = noteSession(newNote("article", article, issue, 0), false, store, () => {}, () => {});
  await s.save({ text: "  ", tags: [] });
  await s.finish();
  assert.equal(saved.length, 0);
  await s.save({ text: "一句话", tags: [] });
  await s.save({ text: "", tags: [] });
  assert.equal(saved[1].note_markdown, null);
  await s.finish();
  await s.finish();
  assert.deepEqual(removed, [saved[0].id]);
});

test("划线清空笔记后保留划线", async () => {
  const { saved, removed, store } = fakeStore();
  const mark = { ...newNote("article", article, issue, 0), target: { scope: "range" } };
  const s = noteSession(mark as unknown as Annotation, true, store, () => {}, () => {});
  await s.save({ text: "", tags: [] });
  await s.finish();
  assert.equal(saved.length, 1);
  assert.equal(removed.length, 0);
});

test("停顿 3 秒自动保存，连续输入只存最后一版", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const saved: string[] = [];
    const saver = autosaver<string>(async (v) => void saved.push(v), () => {});
    saver.change("a");
    mock.timers.tick(AUTOSAVE_MS - 1);
    saver.change("ab");
    mock.timers.tick(AUTOSAVE_MS - 1);
    await settle();
    assert.deepEqual(saved, []);
    mock.timers.tick(1);
    await settle();
    assert.deepEqual(saved, ["ab"]);
    assert.equal(await saver.flush(), true);
    assert.deepEqual(saved, ["ab"]);
  } finally {
    mock.timers.reset();
  }
});

test("保存失败时内容留着，下次再存；保存按顺序进行", async () => {
  const saved: string[] = [];
  const states: SaveState[] = [];
  let fail = true;
  const saver = autosaver<string>(
    async (v) => {
      await settle();
      if (fail) throw new Error("磁盘满了");
      saved.push(v);
    },
    (s) => states.push(s),
  );
  saver.change("一");
  assert.equal(await saver.flush(), false);
  assert.equal(states.at(-1), "error");
  fail = false;
  assert.equal(await saver.flush(), true);
  saver.change("二");
  const first = saver.flush();
  await null; // 等第一次保存开始，之后的输入算下一版
  saver.change("三");
  await Promise.all([first, saver.flush()]);
  assert.deepEqual(saved, ["一", "二", "三"]);
  assert.equal(states.at(-1), "saved");
});
