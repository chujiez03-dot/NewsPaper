# M6 learn

## 职责
- ECDICT 转成带索引的 SQLite（`data/ecdict.db`）：点词查词、词形还原、词频三档（常用 / 较常用 / 少见）、考试标签、柯林斯星级。第一次查词时才打开，按索引取单条，不整个读进内存。
- 简化版 SM-2 复习间隔（`schedule`，三个评分：不认识 / 模糊 / 认识）；从段落里取出生词所在的句子（`sentence_at`）。
- 长句拆分（`split.rs`）：接口 `SentenceSplitter`，现在是规则版 `RuleSplitter`（只看标点和少数引导词：which / who 等引出的从句、句首 Because / Although 等、but、分号、带新主语的 and、成对破折号、句中的 because / although），主句和从句两层。**拿不准一律不拆**：列举、数字里的逗号、引号和括号里的标点、太短的句子、拆出的段少于 3 个词都不拆。各段拼起来必须等于原句；`split_checked` 会检查任何实现，不合格就退回整句。以后接 UDPipe 只要实现同一个接口。
- AI 接口（`ai.rs`）：`AiClient`（`configured` / `run` / `cancel`）和 `ask`。M8 做好后实现这个接口，在 `src-tauri` 里换掉现在的 `NoAi` 即可。**`AiRequest` 只有三个字段：编号、用途、选中的文字**，不要为了上下文加别的字段。`ask` 在没配置时直接返回，不检查也不碰接口；配置了就先核对选中的文字确实出现在那篇文章里（空白当作相同）、不超过 1500 字，再发。结果是纯文本。ai_cache 的读写、取消和超时重试、白话错误、用量都归 M8。
- 生词本的读写在 `crates/library`（`vocab.rs`），本模块只算，不碰资料库。
- 界面在 `app/ui/learn/`：翻译卡片和拆句卡片里的「请 AI 讲解」（没配置 AI 时按钮灰掉，旁边写「尚未配置 AI」，点了不报错也不发请求；结果以纯文本显示，不当 HTML 或 Markdown 渲染）、拆句卡片（选中一段 8 词以上的文字后工具条上的「拆句」；原句始终在最上面，标明「按规则自动拆分，可能不准」，可一键收起）、查词卡（选中单个英文词后工具条上的「查词」）、生词本页（搜索、移出和撤销、回到原文、复习）。接线在 `app/src-tauri/src/learn.rs`。

## 词典数据
```powershell
pwsh -File crates/learn/fetch-ecdict.ps1
```
下载固定提交的 `ecdict.csv`（约 63 MB，校验 SHA-256，MIT 许可），转成 `crates/learn/data/ecdict.db`（约 40 万词条，45 MB）。`data/` 不提交。保留：有词频、考试标签、星级的词条，以及所有带中文释义的单个词。词典没装时查词卡提示，生词本照常能用。
开发时界面从该位置读；发布版从资源目录读 `ecdict.db`，由 M9 打包时放进去（连同 `ECDICT-LICENSE`）。环境变量 `DUIBAO_DICT`（仅调试版）可换路径。

## 还没做
- 段落旁的「译」按钮，以及段后展开 / 悬停 / 全文对照三种显示方式（高优先级，等 M8 接好真实 AI 之后再补）。
- 拆句只做两层，不识别分词短语、同位语、`that` 从句；UDPipe 后端（评估见 docs/PROGRESS.md）。
- 生词行间注释、本篇词汇预习、短语、专有名词卡、朗读、学习统计、「学习」总开关。
- 单击单词直接出卡片（现在是选中单词再点「查词」，免得和标注点击冲突）。
- 生词本导出 CSV / Anki / Obsidian（M7）。

## 不该做的事
- 不调用任何网络服务（翻译、讲解归 M8）。
- 不把整部词典读进内存；不改文章文本。

## 测试
```powershell
cargo test -q -p duibao-learn
```
词条和句子全部自编（`tests/learn.rs`、`tests/split.rs`、`tests/ai.rs`）；AI 测试用假的 `AiClient`，验证没配置时不碰接口、请求里只有选中的文字；拆句有随机输入测试，保证任何输入都不丢字、拼得回原文。
