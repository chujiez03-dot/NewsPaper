import assert from "node:assert/strict";
import { test } from "node:test";

import {
  articlesOf,
  articleKey,
  articleValue,
  chooseArticle,
  chooseIssue,
  emptyFilter,
  fromSaved,
  goneLabel,
  isEmpty,
  issueKey,
  issueValue,
  onlyTag,
  pageCount,
  sameFilter,
  tagCollections,
  toQuery,
} from "./overview.ts";
import type { Collection } from "./types.ts";

const tide = { ...emptyFilter(), tag: "潮汐" };

test("分页换算成偏移", () => {
  const q = toQuery(tide, true, 2);
  assert.deepEqual([q.offset, q.limit, q.deleted, q.tag], [100, 50, true, "潮汐"]);
  assert.deepEqual([0, 50, 51].map(pageCount), [1, 1, 2]);
});

test("主题本的条件存取一致，分页不带回来", () => {
  const filter = { ...tide, keyword: "tide", color_id: 2 };
  assert.deepEqual(fromSaved(toQuery(filter, true, 3)), filter);
  assert.ok(sameFilter(filter, { ...filter, keyword: " tide " }));
  assert.ok(!sameFilter(filter, { ...filter, unanchored: true }));
  assert.ok(isEmpty({ ...emptyFilter(), keyword: "  " }));
});

test("只有纯标签的主题本能手工收录", () => {
  assert.equal(onlyTag(tide), "潮汐");
  assert.equal(onlyTag({ ...tide, color_id: 1 }), null);
  assert.equal(onlyTag(emptyFilter()), null);
  const collection = (id: number, filter: typeof tide): Collection => ({
    id,
    name: "c",
    filter: toQuery(filter, false, 0),
    created_at: "",
  });
  const all = [collection(1, tide), collection(2, { ...tide, keyword: "x" })];
  assert.deepEqual(tagCollections(all).map((c) => c.id), [1]);
});

test("期数和文章联动", () => {
  const issue = { paper: "示例日报", date: "2030-01-01" };
  const article = { ...issue, slug: "A1-a", title: "Made Up" };
  const other = { ...article, date: "2030-01-02" };

  const picked = chooseArticle(tide, articleKey(article));
  assert.equal(issueValue(picked), issueKey(issue));
  assert.equal(articleValue(picked), articleKey(article));
  assert.deepEqual(articlesOf([article, other], picked), [article]);
  assert.equal(articlesOf([article, other], tide).length, 2);
  assert.equal(chooseArticle(picked, "").date, issue.date);
  assert.equal(chooseIssue(picked, issueKey(other)).slug, null);
  assert.equal(chooseIssue(picked, "").date, null);
});

test("这一期删了：标为「原文已删除」，各种范围的笔记都不能跳转", () => {
  const gone = { issue_id: null, article_id: null };
  for (const scope of ["range", "article", "issue"] as const) {
    assert.equal(goneLabel(gone, scope), "原文已删除");
  }
});

test("期还在、只是文章没了：另一种提示；整期笔记不受影响", () => {
  assert.equal(goneLabel({ issue_id: 3, article_id: null }, "range"), "原文章不在资料库");
  assert.equal(goneLabel({ issue_id: 3, article_id: null }, "article"), "原文章不在资料库");
  assert.equal(goneLabel({ issue_id: 3, article_id: null }, "issue"), null);
});

test("期和文章都在：可以跳转", () => {
  assert.equal(goneLabel({ issue_id: 3, article_id: 9 }, "range"), null);
});
