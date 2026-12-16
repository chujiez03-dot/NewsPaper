# M9 release

## 职责
- 安装包（目标 < 30 MB，含词典和 pdfium.dll）、GitHub Release、Tauri 自动更新（更新地址可配置）。
- 「帮助 → 生成诊断包」、设置导入导出、首次启动 4 步引导。

## 输入 → 输出
版本 tag `vX.Y.Z` → Release 上的 NSIS 安装包和更新清单。现有流程：`.github/workflows/release.yml`。

## 不该做的事
- 仓库和安装包里不放样张 PDF、key、更新签名私钥（私钥只放 GitHub Secrets）。
- 不在阅读中途弹更新；不要求管理员权限。
- 不顺手改功能模块。
