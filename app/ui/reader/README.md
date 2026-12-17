# M4 reader

## 职责
- 书架、本期目录、文章阅读、原版对照（Tab 切换，定位当前段落）。
- 字号 14–40 px（默认 22）、行距、字体、界面缩放 80%–250%、四种主题；滚动 / 分页。
- 进度和「上次读到这里」、继续阅读、段落复制（可附出处）、书签入口、图片放大。
- 长列表虚拟滚动；打开文章 < 200 ms。

## 输入 → 输出
经 src-tauri 命令读 M3 的文章、图片、进度 → 界面；写回进度和设置。

## 不该做的事
- 不做划线和笔记（M5）、查词翻译（M6/M8），只留好挂载点。
- 段落元素的文字内容不得改动（见 contracts「文章 HTML」），否则标注偏移会错。
- 按钮不小于 44×44 px；不做只能靠悬停触发的功能；不用重动画。

## 分阶段
| 阶段 | 内容 | 状态 |
|---|---|---|
| 一 | 导入（最小版）、书架、目录、阅读、缩放、字号、主题、进度、广告页看图 | 完成 |
| 二（第一批） | Tab 原版对照和段落高亮、缩放拖动、点原版跳文章 | 完成 |
| 二（第二批） | 段落复制、图片放大、书签 | 完成 |
| 三（第一批） | 排版设置（可单期）、图片显示、主题自动切换、顶栏淡出、专注模式、F1、低内存关动画 | 完成 |
| 三（第二批） | 分页模式、左右分屏 | 完成 |
| 增补 | 阅读时左侧本期目录侧栏 | 完成 |
| 增补 | 书架改版：最新一期大卡片，按年月日分组 | 完成 |
| 增补 | 目录页改两栏（首页图 + 紧凑目录），和阅读侧栏共用组件 | 完成 |
| 增补 | 框选取字：原版里拖框取字，弹窗复制。阶段一文字层，阶段二 OCR 兜底 | 完成（阶段二待真实应用试用） |

## 文件
| 文件 | 内容 |
|---|---|
| `Reader.svelte` | 页面切换、设置、导入、快捷键 |
| `Shelf` `IssueHome` `ArticleView` `OriginalView` `TopBar` `.svelte` | 各视图 |
| `ImageZoom` `Bookmarks` `.svelte` | 插图全屏查看、书签页 |
| `SettingsPanel` `Help` `.svelte` | 设置面板、快捷键说明 |
| `shelf.ts` | 书架分组和默认展开规则，有测试 |
| `paged.ts` | 分页的页号、当前段落、进度，有测试 |
| `SidePage.svelte` | 分屏时右侧的原版页 |
| `IssueToc.svelte` + `sidebar.ts` | 本期目录（目录页和阅读侧栏共用）；分组、键盘移动和显隐规则有测试 |
| `copy.ts` | 复制的文字和出处格式，有测试 |
| `original.ts` | 坐标换算（pt → 150 dpi 像素）、点击命中、缩放，有测试 |
| `VirtualList.svelte` + `virtual.ts` | 变高虚拟滚动（书架、目录） |
| `api.ts` / `types.ts` | 命令封装；类型按契约手写 |
| `settings.ts` / `progress.ts` | 纯逻辑，有测试 |
| `mock.ts` | 开发用假数据，内容全部编造，发布版不打包 |

接线在 `app/src-tauri/src/`：`lib.rs`（资料库、asset 放行、单实例）、`commands.rs`、`import.rs`（importer → layout → library，解析和排版时不持资料库锁）。

## 命令
| 命令 | 用途 |
|---|---|
| `get_settings` `set_setting` | `ui.zoom` `ui.theme` `ui.day_theme` `reader.font_size` `reader.last_read_marker` `reader.copy_source` `reader.copy_always` `reader.line_height` `reader.para_gap` `reader.margin` `reader.font` `reader.images` `ui.theme_mode` `ui.night_theme` `ui.night_from` `ui.night_to` `ui.animations` `ui.auto_hide_bar` `reader.paged` `reader.split` `reader.toc_open` `shelf.open` |
| `list_issues` `get_toc` `get_article` | 书架、目录、文章和进度 |
| `list_bookmarks` `add_bookmark` `delete_bookmark` `restore_bookmark` | 书签 |
| `get_issue_settings` `set_issue_setting` | 单期排版设置（字号、行距、段距、页边距、字体、图片） |
| `page_regions` | 本期各文章和段落在版面上的区域 |
| `extract_region_text` | 框选取字：`issue_id`、页面序号（`toc.pages` 的下标）、区域（pt）→ 文字和状态；读该期 `原版.pdf`，用完释放 |
| `save_progress` `last_read` | 上次读到这里、继续阅读 |
| `import_pdfs`（事件 `import_progress`） | 依次导入 |

资料库固定在「文档\读报资料库」。asset 协议只放行其中的 `报纸/`。

## 快捷键
Ctrl + 加号 / 减号 / 0：界面缩放；Ctrl + 滚轮：文章里调字号，原版里缩放图片。
Ctrl + B：收起或展开左侧本期目录。
Ctrl + D：给点过的段落（没点过就是当前段落）加书签。
F1：快捷键说明。Esc：关闭弹出的窗口、退出专注模式；在目录页返回书架。
目录页（以及焦点在侧栏里时）：上下键选择，Enter 打开文章或收起栏目。
分页阅读时：← → 、PageUp / PageDown、空格（Shift 往前）、Home / End、滚轮翻页。
Tab：文章和原版之间切换（设置面板打开时 Tab 照常移动焦点，Shift+Tab 不受影响）。
原版视图里按 X（或点工具栏「框选取字」）：拖出矩形取字，弹窗只有「复制」「关闭」；Esc 取消或关闭。下拉框有焦点时 X 不触发。

## 原版页面的内存
一次只有一张页面图。WebView2 会把解码过的大图留在 GPU 进程里，所以 `tauri.conf.json` 里关掉了 GPU 光栅化
（`additionalBrowserArgs`；改它时要保留前面 Tauri 默认的 `--disable-features`）。

## 开发和测试
```powershell
cd app; npm test
```
```powershell
cargo test -q -p duibao --release
```
- 在普通浏览器打开 `npm run dev` 的地址会用假数据。浏览器里不模拟界面缩放，要看 115% 的效果就把窗口按比例缩小。
- 调试版认两个环境变量：`DUIBAO_LIBRARY`（换资料库目录）、`DUIBAO_PDFIUM_DIR`（换 pdfium.dll 目录）。

## 设置的取值

- 页边距「窄 / 中 / 宽」是行宽 40 / 32 / 26 em。
- 「系统大字体」用系统界面字体，并按字号的 1.15 倍显示。
- 低内存判断用 `navigator.deviceMemory`（只给 2、4、8 这样的档位），小于 6 时默认关动画；用户勾选过就以用户为准。

## 框选取字

- 用来补救文章切分出错。只在原版大图视图里；坐标按 150 dpi 像素换算成 pt（`original.ts` 的 `selectionRect`，小于 6 pt 当手滑）。
- 先取 PDF 文字层；框内没有文字或乱码时才用 Windows OCR（在 importer 里做）。OCR 结果弹窗顶部提醒「可能有错字」（`OCR_WARNING`）。
- 说不出文字时的话在 `regionNotice`：没装英文识别语言时说明去哪里添加；其余是「这个区域没有可取的文字，可能是图片」。命令返回 `kind` 和 `source`。
- 不保存任何东西，不改文章、标注或数据库。

## 本期目录

- 按栏目分组，栏目可收起；一篇一行，右侧小字是版号；已读变淡；「排版可能有误」是小圆点。收起的栏目不生成行。
- 栏目收起状态目录页和侧栏共用，只在本次打开应用期间记住；换到某篇时它所在的栏目自动展开。
- 目录页：左边首页（先缩略图，再换整版图，只加载这一期，窗口窄于 700 px 不显示），右边目录；高亮上次读到的那篇。
- 侧栏：只在文章页显示，专注模式下隐藏，高亮当前篇，底部是广告页入口。
- 侧栏没手动收起或展开过时，内容区不小于 1100 px 才展开；手动选择记在 `reader.toc_open`。
- 开着分屏且「目录 + 900 px」放不下时目录让位；Ctrl+B 临时打开（右侧原版页暂时收起），不记住。

## 分页和分屏

- 分页是把正文排成横向多栏，一栏一页。段落元素的文字不变，跨页的段落由浏览器自己断开。
- 分页时「复制本段」「加书签」在底栏，作用于点过的段落（没点过就是本页的段落）。
- 分屏默认关闭，内容区宽度不足 900 px 时不显示右侧。右侧跟着当前段落换版和高亮，点一下进完整原版。
