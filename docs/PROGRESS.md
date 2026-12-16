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

## M1 importer（2026-12-16）

### 做了
- `crates/importer`：文字/字体/坐标/图片位置提取、报头期号（文件名兜底、周末版归周六）、页面分类、跨页拆分、乱码检测、Windows OCR 兜底、WebP 页面图和缩略图、区域高清渲染。接口见模块 README。
- `IssueInfo` 定义在 importer 里，契约没有改动。
- pdfium.dll 用 `crates/importer/fetch-pdfium.ps1` 下载（chromium/8179，不提交）。
- 10 个单元测试、2 个样张测试通过。开发机 release 实测：工作日版 6.8 s / 峰值 259 MB，周末版 13.4 s / 268 MB；限 2 个逻辑核 15.1 s。

### 与 SPEC 不同
- 样张里 B10 是整版付费广告，不是数据页；数据页为 B7、B8、B9、B11。
- 页面图文件名是 `页面/A1.webp`，缩略图是 `页面/A1.thumb.webp`。

### 没做
- pdfium.dll 没有打进安装包（要改 `app/src-tauri/tauri.conf.json` 和 `release.yml`）；src-tauri 也还没接线。
- GitHub Actions 上没有样张和 dll，样张测试会跳过。

### 已知问题 / 待确认
- 低配目标机（4 GB、Win10）没有实测。
- 扫描页（无文字层）的 OCR 分支没有样张可测；只验证了乱码页（A5）走 OCR。没装英文识别语言时标为 `TextSource::None`。
- 分类和版号规则只用两期样张调过；文字很少的图片专题页可能被判为广告（默认隐藏）。
