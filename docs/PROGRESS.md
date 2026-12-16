# 进度

## M0 骨架与契约（2026-12-16）

### 做了
- Cargo workspace + Tauri 2 / Svelte 5 / TypeScript / Vite（`app/`，用 npm）。
- M1–M3、M6–M8 的空 crate；M1–M9 README；CLAUDE.md。
- 契约 v1：`crates/contracts`（Rust 类型）、`docs/contracts`（JSON Schema、schema.sql、约定）。
- `.github/workflows/release.yml`：推 `v*` tag 编译 NSIS 安装包并发布 Release。
- 本机验证：`npm run check`、`cargo test --workspace`、`npm run tauri build` 通过（安装包 3.3 MB）。
- GitHub 验证：仓库为公开；推送 tag `v0.0.1` 后 Actions 全部步骤通过，Release 已发布 `duibao_0.0.1_x64-setup.exe`（3.3 MB）。

### 与 SPEC 不同
- 多了 `crates/contracts`，用来放契约的 Rust 类型。
- 永久链接用文章 slug 而不是版号：`duibao://日期/slug/p3#c112-171`（同一版有多篇文章）。
- M9 没有对应目录，README 在 `app/README.release.md`。

### 没做
- 没有生成 TypeScript 类型（M4 需要时从 JSON Schema 生成或手写）。
- pdfium.dll 打包（M1）、自动更新和签名密钥（M9）。

### 已知问题 / 待确认
- 安装包还没有实际安装试用过（本机只确认了编译出的 exe 能启动）。
- 体积目标 30 MB 含词典：目前外壳 3.3 MB，M6 要控制词典和 UDPipe 模型大小。
- 国内访问 GitHub 不稳定（推送时遇到过连接重置）；M9 要让更新地址可配置。
