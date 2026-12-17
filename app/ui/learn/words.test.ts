import assert from "node:assert/strict";
import { test } from "node:test";
import { brief, dueText, singleWord } from "./words.ts";

test("single word selection", () => {
  assert.deepEqual(singleWord("tide", 4), { word: "tide", offset: 4 });
  assert.deepEqual(singleWord(" tide ", 4), { word: "tide", offset: 5 });
  assert.deepEqual(singleWord("don’t", 0), { word: "don’t", offset: 0 });
  assert.equal(singleWord("two words", 0), null);
  assert.equal(singleWord("1,000", 0), null);
  assert.equal(singleWord("", 0), null);
});

test("brief and due text", () => {
  assert.equal(brief("a\nb\nc\nd"), "a\nb\nc");
  const now = Date.parse("2030-01-01T00:00:00Z");
  assert.equal(dueText(null, now), "还没复习过");
  assert.equal(dueText("2029-12-31T00:00:00Z", now), "现在该复习");
  assert.equal(dueText("2030-01-02T00:00:00Z", now), "明天复习");
  assert.equal(dueText("2030-01-04T00:00:00Z", now), "3 天后复习");
});
