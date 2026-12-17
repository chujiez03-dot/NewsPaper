import assert from "node:assert/strict";
import { test } from "node:test";
import { isWebLink, renderNote } from "./markdown.ts";

test("常用语法能渲染", () => {
  const html = renderNote("**粗** 和 *斜*\n\n- 一\n- 二\n\n> 引用");
  for (const tag of ["<strong>粗</strong>", "<em>斜</em>", "<li>一</li>", "<blockquote>"]) {
    assert.ok(html.includes(tag), tag);
  }
});

test("原始 HTML 只当文字", () => {
  const html = renderNote('<script>alert(1)</script>\n\n<img src=x onerror="alert(1)">');
  assert.ok(!/<(script|img)/i.test(html));
  assert.ok(html.includes("&lt;script&gt;"));
});

test("只有 http 和 https 能成链接", () => {
  assert.ok(renderNote("[a](https://example.com/x)").includes('href="https://example.com/x"'));
  assert.ok(renderNote("<http://example.com>").includes('href="http://example.com"'));
  for (const url of [
    "javascript:alert(1)",
    "JAVASCRIPT:alert(1)",
    "file:///C:/x",
    "data:text/html,x",
    "mailto:a@example.com",
    "duibao://2030-01-01",
    "/relative",
    "//example.com",
  ]) {
    assert.ok(!renderNote(`[a](${url})`).includes("<a "), url);
    assert.ok(!isWebLink(url), url);
  }
  assert.ok(!renderNote("<javascript:alert(1)>").includes("<a "));
});

test("图片不会变成 img", () => {
  assert.ok(!renderNote("![图](https://example.com/a.png)").includes("<img"));
});

test("裸网址不自动变链接", () => {
  assert.ok(!renderNote("见 https://example.com").includes("<a "));
});
