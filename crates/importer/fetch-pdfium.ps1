# 下载与 pdfium-render（pdfium_8179）匹配的 pdfium.dll 到 pdfium/（不提交）。
$ErrorActionPreference = 'Stop'
$dir = Join-Path $PSScriptRoot 'pdfium'
$tmp = Join-Path ([IO.Path]::GetTempPath()) "pdfium-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force $dir, $tmp | Out-Null
$url = 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-win-x64.tgz'
Invoke-WebRequest $url -OutFile (Join-Path $tmp 'pdfium.tgz')
& "$env:SystemRoot\System32\tar.exe" -xzf (Join-Path $tmp 'pdfium.tgz') -C $tmp
Copy-Item (Join-Path $tmp 'bin\pdfium.dll') $dir
Copy-Item (Join-Path $tmp 'LICENSE') $dir
Remove-Item -Recurse -Force $tmp
