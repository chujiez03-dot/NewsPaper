# M9 release

读报的安装包、发布流程和安装说明。

## 安装（给使用者）

1. 从 GitHub 的 Releases 页面下载 `duibao_版本号_x64-setup.exe`，双击运行。
2. **安装包没有数字签名**，所以 Windows SmartScreen 会弹出蓝色提示「Windows 已保护你的电脑」。这是正常的，不是病毒：
   - 点提示里的 **「更多信息」**；
   - 然后点出现的 **「仍要运行」**。
3. 安装向导是中文的，一路点「下一步」即可。不需要管理员权限，装在当前用户的目录里。
4. 安装包自带运行所需的全部组件（PDF 读取库、英汉词典、Microsoft WebView2 运行时），**安装和使用都不需要联网**。
5. 第一次打开时书架是空的，会有图文引导：点「导入报纸」选 PDF，或把 PDF 文件拖进窗口。

可选校验：Releases 页面上的 `SHA256SUMS.txt` 是安装包的 SHA-256；在 PowerShell 里运行 `Get-FileHash 安装包.exe`，结果应与它一致。

### 数据在哪里、怎么卸载
- 所有数据在 `文档\读报资料库\`（导入的报纸、标注、生词本、设置）。可以整个复制备份。
- 卸载：设置 → 应用 → 已安装的应用 → 读报 → 卸载。**卸载不会删除资料库**，需要时自己删除这个文件夹。
- 导出文件夹默认是空的，读报不会往任何其他位置写文件，直到你在「导出」里自己选择。

### 没有的功能
- **没有自动更新。** 新版本要自己到 Releases 页面下载、覆盖安装（资料库不受影响）。
- AI 翻译和讲解尚未配置，相关按钮是灰色的，写着「尚未配置 AI」。

### 机器要求
Windows 10 或 11（64 位）；按 4 GB 内存、双核、无独立显卡设计。

## 发布流程（给维护者）

- 版本号：`app/src-tauri/tauri.conf.json` 里的 `version` 是本机构建用的默认值；发布时以标签为准（`v1.2.3` → 1.2.3）。
- **只有推送 `v*` 标签才会触发发布**（`.github/workflows/release.yml`，没有分支触发和手动触发）。流程：`npm ci` → 检查 → 前端测试 → 构建前端 → 下载运行资源 → `cargo test --workspace` → 构建安装包（超过 500 MB 即失败）→ `gh release create --draft` 上传安装包和 `SHA256SUMS.txt`。**创建的是草稿 Release**：只在前面所有步骤都通过后才创建，需要到 GitHub 的 Releases 页面检查后手动点「Publish release」才会公开。工作流权限为 `contents: write`，使用自带的 `GITHUB_TOKEN`。
- 运行资源（`pdfium.dll`、`ecdict.db`、pdfium 的第三方许可证）不在仓库里，由 `app/scripts/fetch-resources.ps1` 下载并校验 SHA-256。
- 本机构建（不推送、不发布）：

  ```powershell
  powershell -File app/scripts/release-build.ps1
  ```

  产物在 `target\release\bundle\nsis\`。构建时需要联网（下载资源和 Microsoft 的离线 WebView2 安装程序）；装好的应用不联网。
- 第三方许可证清单由 `node scripts/gen-licenses.mjs`（在 `app/` 下）生成，依赖变化后重新运行并提交。
- 体积：约 305 MiB，其中 WebView2 离线安装程序约 295 MB。确认目标机已有 WebView2 时，可把 `tauri.conf.json` 的 `webviewInstallMode` 改成 `embedBootstrapper`，安装包降到约 30 MB。

## 不该做的事
- 仓库和安装包里不放样张 PDF、key、签名私钥；不提交 `pdfium.dll`、词典、模型、webp。
- 不做自动更新；不在阅读中途弹任何提示；不要求管理员权限。
- 不顺手改功能模块。
