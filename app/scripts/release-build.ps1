# 构建发布用安装包：CI 和本机共用同一个脚本，本机跑通就等于 CI 的构建部分跑通。
# 用法（在仓库任意位置）：
#   powershell -File app/scripts/release-build.ps1 [-Version 1.2.3]
# 不推送、不发布任何东西；只在 target/release/bundle/nsis/ 产出安装包，并写 SHA256SUMS.txt。
param([string]$Version = '', [switch]$SkipFetch)
$ErrorActionPreference = 'Stop'
$app = Resolve-Path (Join-Path $PSScriptRoot '..')
$hardLimit = 500MB

# 1. 运行资源：pdfium.dll、词典、许可证（下载，不提交）
if (-not $SkipFetch) { & (Join-Path $PSScriptRoot 'fetch-resources.ps1') }

# 2. 版本号以参数为准（CI 里取自 tag）；不给就用 tauri.conf.json 里的
$tauriArgs = @('run', 'tauri', 'build')
$cfg = Join-Path $app 'src-tauri\tauri.release.json'
if (Test-Path $cfg) { Remove-Item $cfg }
if ($Version) {
    if ($Version -notmatch '^\d+\.\d+\.\d+([-+][0-9A-Za-z.-]+)?$') { throw "版本号格式不对：$Version" }
    [IO.File]::WriteAllText($cfg, "{`"version`":`"$Version`"}", (New-Object Text.UTF8Encoding $false))
    $tauriArgs += @('--', '--config', 'src-tauri/tauri.release.json')
}

# 3. 构建（需要联网：下载 Microsoft 的离线 WebView2 安装程序；应用本身不联网）
Push-Location $app
try {
    & npm @tauriArgs
    if ($LASTEXITCODE -ne 0) { throw 'tauri build 失败' }
} finally {
    Pop-Location
    if (Test-Path $cfg) { Remove-Item $cfg }
}

# 4. 检查产物
$out = Join-Path $app '..\target\release\bundle\nsis'
$installers = @(Get-ChildItem $out -Filter '*-setup.exe' | Sort-Object LastWriteTime -Descending)
if (-not $installers) { throw "没有找到安装包：$out" }
$setup = $installers[0]
if ($Version -and $setup.Name -notlike "*_${Version}_*") { throw "安装包版本不对：$($setup.Name)" }
if ($setup.Length -gt $hardLimit) { throw "安装包 $([math]::Round($setup.Length/1MB,1)) MB，超过 500 MB 上限" }
$hash = (Get-FileHash $setup.FullName -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText((Join-Path $out "SHA256SUMS.txt"), "$hash  $($setup.Name)`n", (New-Object Text.UTF8Encoding $false))
Write-Host ("安装包：{0}  {1:N2} MiB  SHA256 {2}" -f $setup.FullName, ($setup.Length / 1MB), $hash)
if ($env:GITHUB_OUTPUT) { "installer=$($setup.FullName)`nsums=$(Join-Path $out 'SHA256SUMS.txt')" | Add-Content $env:GITHUB_OUTPUT }
