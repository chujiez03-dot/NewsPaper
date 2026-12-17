# 读报 duibao

Windows 桌面阅读器：WSJ 印刷版 PDF → 重排阅读 + 标注 + 英语学习。详细设计见 docs/SPEC.md（需要时只读相关章节）。

## 规则
- 每次会话只做一个模块，只改该模块目录；需要改 docs/contracts/（含 crates/contracts）或其他模块时先问我。
- 先读：本文件 → 模块 README → 相关契约 → docs/PROGRESS.md。
- 先给计划，我确认后再写代码。
- 不顺手重构别的模块。
- 测试输出只打印失败项和统计。
- 按低配电脑设计：4 GB 内存、无独显、Windows 10。
- fixtures/ 里的 PDF 不提交；不在代码里写任何 key。
- 会话结束前更新 docs/PROGRESS.md（做了什么、没做什么、已知问题）。

## 模块
M0 骨架 | M1 crates/importer | M2 crates/layout | M3 crates/library | M4 app/ui/reader
M5 app/ui/annotate | M6 crates/learn | M7 crates/export | M8 crates/ai | M9 发布（app/README.release.md）
app/src-tauri 只做接线。

## 命令
- Rust 测试：`cargo test -q`（根目录）
- 前端检查：`npm run check`；运行 `npm run tauri dev`；打包 `npm run tauri build`（在 app/ 下）
