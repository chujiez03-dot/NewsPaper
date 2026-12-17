# 下载 ECDICT（MIT 许可，固定到一个提交）并转成 data/ecdict.db。data/ 不提交。
# 需要 cargo。约下载 63 MB。
$ErrorActionPreference = 'Stop'
$commit = '39cfb9672c0906b63569e0453c2e6abfb9ab182a'
$sha256 = 'd1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc'
$dir = Join-Path $PSScriptRoot 'data'
$tmp = Join-Path ([IO.Path]::GetTempPath()) "ecdict-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force $dir, $tmp | Out-Null
try {
    $base = "https://raw.githubusercontent.com/skywind3000/ECDICT/$commit"
    $csv = Join-Path $tmp 'ecdict.csv'
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest "$base/ecdict.csv" -OutFile $csv
    if ((Get-FileHash $csv -Algorithm SHA256).Hash -ne $sha256) { throw 'ecdict.csv 校验失败' }
    Invoke-WebRequest "$base/LICENSE" -OutFile (Join-Path $dir 'ECDICT-LICENSE')
    cargo run --release -q -p duibao-learn --example build_dict -- $csv (Join-Path $dir 'ecdict.db')
    if ($LASTEXITCODE -ne 0) { throw '词典转换失败' }
} finally {
    Remove-Item -Recurse -Force $tmp
}
