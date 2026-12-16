# M2 layout（唯一的难点）

## 职责
- 按版面字号分布判断正文（正文不写死字体名；小标题、图片说明用到 WSJ 的字体族名）；识别标题、导语、署名、图片说明、版权行、引语框、小标题、栏目名、跳转行。
- 去杂质：页眉页脚、斜向水印、图表坐标数字、重复引语框；行末断词用词典判断是否保留连字符。
- 分栏与阅读顺序；跳版拼接（标题不同时靠署名和首尾句）；首字放大接回段首。
- 插图定位并绑定说明、署名；给每篇打置信度。
- 回归测试：对 fixtures/ 跑一遍，输出 HTML 报告和「文章完整率」（目标 ≥ 95%）。

## 输入 → 输出
一期的 `PageDocument` 列表 → `Article` 列表 + `IssueManifest`。图表裁图通过调用方传入的渲染接口完成。

## 不该做的事
- 不直接读 PDF（M1）、不写数据库或 HTML 文件（M3）。
- 不用 AI；不追求通用版式，只针对 WSJ。
- 不为单期样张写特例规则而不跑全部回归。

## 接口
```rust
analyze(meta: &IssueMeta, pages: &[PageDocument], cropper: &mut dyn Cropper) -> Layout
```
- `Layout { manifest, articles, stats }`；`stats` 是正文行总数和归到文章里的行数，用来发现整块漏掉的内容。
- `IssueMeta` 由调用方从 importer 结果里填。`Cropper::crop(page, rect, name)` 由调用方实现（用 importer 的区域渲染），返回相对路径和像素尺寸；裁图失败只记 `figure_crop_failed`。
- 库里不读写文件。断词词典 `data/words.txt`（SCOWL en_US-60，文件头的版权声明要保留）编译进库。

## 代码分工
| 文件 | 内容 |
|---|---|
| `lines.rs` | span → 行（同一基线续接，防串栏） |
| `roles.rs` | 正文字号/字体族统计，给每行定角色 |
| `columns.rs` | 一页之内：标题、分栏成段、归属、阅读顺序 |
| `jump.rs` | 跳版和跨页拼接 |
| `article.rs` | 分段、首字下沉 |
| `text.rs` | 断词、署名、slug |
| `figures.rs` | 照片/图表、说明、署名 |
| `score.rs` | 置信度 |

告警值：`broken_sentence`、`truncated_end`、`very_short`、`ocr`、`jump_unmatched`、`figure_crop_failed`。

## 测试
`cargo test -q -p duibao-layout`
- `tests/synthetic.rs`：手工搭的最小版面，不需要样张，CI 上也跑。
- `tests/regression.rs`：两期样张对照 `fixtures/golden/<日期>.txt`。缺样张、pdfium.dll 或标注时跳过。报告在 `target/layout-report/<日期>/index.html`。
- 页面对象缓存在 `target/tmp/layout-cache/`；importer 改过后设环境变量 `LAYOUT_REIMPORT=1`。

### 标注格式（每行一个标记）
| 标记 | 含义 |
|---|---|
| `T 标题` / `O 标题` | 必须有的文章 / 可有可无的文章 |
| `+ 标题` | 继续给前面某篇补标注 |
| `P A1 A6` | 占哪些版 |
| `S …` / `E …` | 正文开头 / 结尾的几个词 |
| `A …` | 中间的锚点（按栏首抽样），必须按顺序出现 |

### 文章完整率
一篇 `T` 算完整：标题一致，开头和结尾对得上，版号一致，锚点齐全且顺序对，没有断句告警。比较时只看字母和数字。目标每期 ≥ 95%。
正文中间漏掉的内容如果刚好没有锚点，这个指标发现不了；插图和说明的对错也没有标注。
