# M3 library

## 职责
- 资料库文件夹结构（见 SPEC「资料库与存储结构」），根目录由调用方传入，本模块没有默认路径。
- 入库：按 PDF 的 SHA-256 去重，写 library.db（docs/contracts/schema.sql）、文章 HTML、本期.json。
- 文章全文索引；搜索（标题、正文、笔记、标签，按日期和版块筛选）。
- 标注、颜色、书签、标签、收藏、阅读进度、设置的读写；软删除支持撤销。
- 重新识别版面时保留标注并重新定位。每周备份，保留 8 份。

## 输入 → 输出
`Article`、`IssueManifest`、`Annotation`、原 PDF → 资料库文件和查询接口。

## 不该做的事
- 不解析 PDF、不做版面分析、不做界面。
- 其他模块不得绕过本模块直接写 library.db。
- 不修改原版.pdf；不存 AI key。

## 接口
```rust
let mut lib = Library::open(root)?;          // 不存在就新建

match lib.stage(pdf)? {                      // 复制 PDF 到临时目录并查重
    Stage::Duplicate { issue_id } => { /* 已入库 */ }
    Stage::New(staging) => {
        // importer.import(&staging.pdf(), staging.dir(), ..)，layout 裁图也写进 staging.dir()
        let id = lib.commit(staging, &manifest, &articles)?;
    }
}
```
| 用途 | 方法 |
|---|---|
| 书架、目录、文章 | `issues` `issue` `toc` `article` `find_article` `paragraphs` |
| 文件位置 | `root` `issue_dir` `article_html` |
| 删除一期 | `delete_issue`（文件夹移到 `回收站/`） |
| 搜索 | `search(&SearchQuery)` |
| 标注 | `save_annotation` `annotation` `annotations(&AnnotationFilter)` `delete_annotation` `restore_annotation` |
| 汇总页 | `annotation_page(&AnnotationQuery)`（分页，带总数）`annotation_facets` |
| 主题本 | `collections` `save_collection` `delete_collection` |
| 批量标签 | `tag_annotations` |
| 颜色 | `colors` `save_color` `delete_color` |
| 生词本 | `record_lookup` `add_word` `remove_word` `restore_word` `vocab_page` `vocab_word` `vocab_contexts` `due_words` `review_word` |
| 书签 | `add_bookmark` `bookmarks` `delete_bookmark` `restore_bookmark` |
| 标签 | `tags` `rename_tag` `merge_tags` `delete_tag` `article_tags` `set_article_tags` `issue_tags` `set_issue_tags` |
| 收藏、稍后读 | `set_flag` `flagged` |
| 进度 | `save_progress` `add_reading_time` `progress` `last_read` |
| 设置 | `setting` `set_setting` `issue_setting` `set_issue_setting` |
| 重新识别 | `relayout(issue_id, &manifest, &articles)` → `RelayoutReport` |
| 备份 | `backup_if_due(notes_dir)` `backup_now(notes_dir)` |

## 调用方要注意
- `Library` 不能跨线程共享，src-tauri 里用 `Mutex` 包起来。导入耗时的是 importer 和 layout，只在 `stage`、`commit` 时加锁。
- 同一资料库只开一个实例：桌面应用靠 `tauri-plugin-single-instance` 保证；库本身不加锁，直接调用库的代码要自己保证。`open` 只清理已结束的导入会话，进行中的和来历不明的暂存文件夹不动。
- `stage` 返回的 `Staging` 丢弃时会删掉临时目录。
- `commit` 遇到同一报纸同一天的另一个文件返回 `Error::DateConflict`；要替换就调 `relayout` 或先 `delete_issue`。
- `save_annotation` 按出处的报纸、日期、slug 关联期和文章；传入的 `permalink` 忽略，颜色只取 `id`。
- `relayout` 之前，调用方先把新的裁图写进 `issue_dir`。
- `add_reading_time` 的 `day` 用本地日期。
- 库内保存的路径相对根目录、用 `/`；`Toc.pages` 和插图路径相对本期文件夹。

## 重新定位规则
按 slug 和标题对上旧文章（保住文章 ID、收藏、标签、进度）。划线用原文片段 + 前后文查找，空白和段落边界视为一个空格，偏移按码点。先找原文章，再找全期。原文不足 20 个字且前后文几乎对不上时不认，标 `anchored = false`。

## 还没做
- 手动修正（`corrections` 表）的重放：payload 格式未定，做编辑模式时一起定。
- AI 缓存、专有名词的读写（M8、M6 以后用到时加）。生词本已做（`vocab.rs`，表版本 1 就有，不需要迁移）。

## 测试
```powershell
cargo test -q -p duibao-library --release
```
`tests/fixtures.rs` 用两期样张跑 importer → layout → library，缺样张或 pdfium.dll 时跳过；其余用手工构造的数据。
