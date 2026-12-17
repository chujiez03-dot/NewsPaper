# M6 learn

## 职责
- ECDICT 转成带索引的 SQLite（`data/ecdict.db`）：点词查词、词形还原、词频三档（常用 / 较常用 / 少见）、考试标签、柯林斯星级。第一次查词时才打开，按索引取单条，不整个读进内存。
- 简化版 SM-2 复习间隔（`schedule`，三个评分：不认识 / 模糊 / 认识）；从段落里取出生词所在的句子（`sentence_at`）。
- 生词本的读写在 `crates/library`（`vocab.rs`），本模块只算，不碰资料库。
- 界面在 `app/ui/learn/`：查词卡（选中单个英文词后工具条上的「查词」）、生词本页（搜索、移出和撤销、回到原文、复习）。接线在 `app/src-tauri/src/learn.rs`。

## 词典数据
```powershell
pwsh -File crates/learn/fetch-ecdict.ps1
```
下载固定提交的 `ecdict.csv`（约 63 MB，校验 SHA-256，MIT 许可），转成 `crates/learn/data/ecdict.db`（约 40 万词条，45 MB）。`data/` 不提交。保留：有词频、考试标签、星级的词条，以及所有带中文释义的单个词。词典没装时查词卡提示，生词本照常能用。
开发时界面从该位置读；发布版从资源目录读 `ecdict.db`，由 M9 打包时放进去（连同 `ECDICT-LICENSE`）。环境变量 `DUIBAO_DICT`（仅调试版）可换路径。

## 还没做
- 长句拆分（第二阶段，开始前先评估 UDPipe）；AI 翻译和讲解的接口（第三阶段）。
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
词条全部自编（`tests/learn.rs`）。
