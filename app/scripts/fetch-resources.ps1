# 下载安装包要带的运行资源到 app/src-tauri/resources/（不提交）：
#   pdfium.dll 及其第三方许可证、ecdict.db 及 ECDICT 许可证。
# 本地和 GitHub Actions 共用。下载的文件都核对 SHA-256，缺任何一个就失败。
# 需要 cargo（词典转换用）。构建出的应用本身不联网，下载只发生在打包时。
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$res = Join-Path $root 'app\src-tauri\resources'
$lic = Join-Path $res 'licenses'
New-Item -ItemType Directory -Force $res, $lic | Out-Null

# ---- pdfium（bblanchon/pdfium-binaries chromium/8179，与 pdfium-render 匹配）----
$pdfiumUrl = 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-win-x64.tgz'
$pdfiumSha = '836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6'
$tmp = Join-Path ([IO.Path]::GetTempPath()) "duibao-res-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    $ProgressPreference = 'SilentlyContinue'
    $tgz = Join-Path $tmp 'pdfium.tgz'
    Invoke-WebRequest $pdfiumUrl -OutFile $tgz
    if ((Get-FileHash $tgz -Algorithm SHA256).Hash -ne $pdfiumSha.ToUpper()) { throw 'pdfium 校验失败' }
    & "$env:SystemRoot\System32\tar.exe" -xzf $tgz -C $tmp
    if ($LASTEXITCODE -ne 0) { throw 'pdfium 解压失败' }
    Copy-Item (Join-Path $tmp 'bin\pdfium.dll') $res -Force
    $dst = Join-Path $lic 'pdfium'
    New-Item -ItemType Directory -Force $dst | Out-Null
    Copy-Item (Join-Path $tmp 'LICENSE') (Join-Path $dst 'LICENSE-pdfium-binaries.txt') -Force
    Copy-Item (Join-Path $tmp 'licenses\*') $dst -Force
} finally {
    Remove-Item -Recurse -Force $tmp
}

# ---- ECDICT 词典（固定提交，转成 SQLite）----
& (Join-Path $root 'crates\learn\fetch-ecdict.ps1')
if ($LASTEXITCODE -ne 0 -and $null -ne $LASTEXITCODE) { throw '词典生成失败' }
$data = Join-Path $root 'crates\learn\data'
Copy-Item (Join-Path $data 'ecdict.db') $res -Force
Copy-Item (Join-Path $data 'ECDICT-LICENSE') (Join-Path $lic 'ECDICT-LICENSE.txt') -Force

foreach ($f in 'pdfium.dll', 'ecdict.db', 'licenses\ECDICT-LICENSE.txt', 'licenses\pdfium\LICENSE-pdfium-binaries.txt') {
    if (-not (Test-Path (Join-Path $res $f))) { throw "缺少 $f" }
}
Write-Host "资源已就绪：$res"
