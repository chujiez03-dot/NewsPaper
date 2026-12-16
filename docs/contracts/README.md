# 数据契约（版本 1）

改动任何一项都要先问。类型在 `crates/contracts/`，`*.schema.json` 由它生成：
`UPDATE_SCHEMAS=1 cargo test -p duibao-contracts`（PowerShell：`$env:UPDATE_SCHEMAS=1`）。

| 文件 | 对象 | 生产者 → 使用者 |
|---|---|---|
| page.schema.json | 页面对象 | M1 → M2 |
| article.schema.json | 文章对象 | M2 → M3、M4 |
| issue.schema.json | 本期清单 本期.json | M2 → M3、M4 |
| annotation.schema.json | 标注对象 | M5 ↔ M3 → M7 |
| schema.sql | library.db | M3 维护；其他模块通过 M3 访问 |

## 通用约定
- 坐标单位 pt，原点在页面左上角，y 向下。
- 字符位置按 **Unicode 码点**计。前端不能直接用 JS 的 `string.length` 下标（那是 UTF-16）。
- 时间 RFC 3339 UTC；日期 `YYYY-MM-DD`。
- JSON 字段名 snake_case。

## 段落 ID
文章内按顺序编号 `p1`、`p2`……生成后不重排、不复用。编辑模式插入或拆分段落时取新号。
重新识别版面后 ID 可能变化，标注靠 `quote` + `prefix` + `suffix` 重新定位。

## 永久链接
- 划线：`duibao://2026-12-16/A1-sample-headline-one/p3#c112-171`
- 跨段划线：`…/p3#c112-p4:20`（到 p4 的第 20 个字符）
- 整篇：`duibao://2026-12-16/A1-sample-headline-one`
- 整期：`duibao://2026-12-16`

## 文章 HTML
资料库里 `文章/<slug>.html` 由 M3 从文章对象生成，UTF-8：
```html
<article data-slug="A1-…" data-date="2026-12-16">
  <h1>标题</h1>
  <p class="subtitle">导语</p>
  <p class="byline">BY …</p>
  <p data-pid="p1">正文</p>
  <h2 data-pid="p2">小标题</h2>
  <figure data-fid="f1"><img src="../图片/…webp" alt=""><figcaption>说明 <small>署名</small></figcaption></figure>
  <blockquote data-pid="p3">引语框</blockquote>
  <ul><li data-pid="p4">列表项</li></ul>
</article>
```
带 `data-pid` 的元素，其 `textContent` 必须与 `Paragraph.text` 完全一致（不加缩进、换行）。
