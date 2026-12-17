# 在干净的 Windows 账号或虚拟机里验证安装包：安装 → 检查文件 → 启动并测时间和内存 → 等你手动试用 → 卸载 → 检查残留。
# 每一步的结果同时写入本脚本所在文件夹的 result.txt。
# 用法：powershell -ExecutionPolicy Bypass -File verify-install.ps1 -Installer .\安装包.exe
# 安装包不指定时，用本文件夹里的 *-setup.exe。
#
# 安全：只在「文档\读报资料库」不存在的账号里运行。这个文件夹已经存在时（说明这个账号用过读报，里面可能有真实数据）
# 脚本在安装之前就停止，什么都不装、不读、不写。脚本全程只用 Test-Path 查这个文件夹在不在，从不读取或写入其中的内容。
param([string]$Installer = '')
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$log = Join-Path $here 'result.txt'
Set-Content -Path $log -Value "读报安装验证  $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')" -Encoding utf8
function Say([string]$text) { Write-Host $text; Add-Content -Path $log -Value $text -Encoding utf8 }
function Ask([string]$question) {
    $a = Read-Host "$question (y=是 n=否，可以再写几个字说明)"
    Add-Content -Path $log -Value "$question -> $a" -Encoding utf8
}
function Webview2 { (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv | Select-Object -First 1 }

try {
    $lib = Join-Path ([Environment]::GetFolderPath('MyDocuments')) '读报资料库'
    if (Test-Path -LiteralPath $lib) {
        Say "停止：这个账号的「文档\读报资料库」已经存在（$lib）。"
        Say '这不是干净账号，为了不碰里面的数据，脚本没有做任何事。请换一个从没用过读报的新账号。'
        return
    }
    if (-not $Installer) { $Installer = (Get-ChildItem $here -Filter '*-setup.exe' | Select-Object -First 1).FullName }
    if (-not $Installer -or -not (Test-Path $Installer)) { throw "找不到安装包：$Installer" }
    Say "安装包：$Installer  $([math]::Round((Get-Item $Installer).Length/1MB,1)) MB"
    Say "系统：$((Get-CimInstance Win32_OperatingSystem).Caption)  内存 $([math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB,1)) GB  逻辑核 $((Get-CimInstance Win32_Processor).NumberOfLogicalProcessors)"
    Say "WebView2 安装前：$(if (Webview2) { Webview2 } else { '没有' })"
    Say '资料库安装前：不存在（符合要求）'

    $sw = [Diagnostics.Stopwatch]::StartNew()
    Start-Process $Installer -ArgumentList '/S' -Wait
    Say "安装耗时：$([int]$sw.Elapsed.TotalSeconds) 秒"
    Say "WebView2 安装后：$(if (Webview2) { Webview2 } else { '没有' })"

    $entry = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' | ForEach-Object { Get-ItemProperty $_.PSPath } |
        Where-Object { $_.DisplayName -like '*duibao*' -or $_.DisplayName -like '*读报*' } | Select-Object -First 1
    if (-not $entry) { throw '没有找到卸载项，安装可能失败' }
    $uninstall = $entry.UninstallString.Trim('"')
    $dir = Split-Path $uninstall -Parent
    Say "安装目录：$dir"
    foreach ($f in 'duibao.exe', 'pdfium.dll', 'ecdict.db', 'licenses\components.json', 'licenses\THIRD-PARTY-RUST.txt', 'licenses\ECDICT-LICENSE.txt', 'licenses\pdfium\LICENSE-pdfium-binaries.txt') {
        Say ('{0,-44} {1}' -f $f, $(if (Test-Path (Join-Path $dir $f)) { '有' } else { '缺！' }))
    }
    Say "安装后大小：$([math]::Round((Get-ChildItem $dir -Recurse -File | Measure-Object Length -Sum).Sum/1MB,1)) MB"

    $exe = Join-Path $dir 'duibao.exe'
    $sw.Restart()
    $p = Start-Process $exe -PassThru
    while (-not $p.MainWindowHandle -and $sw.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 50; $p.Refresh() }
    Say "启动到出现窗口：$($sw.ElapsedMilliseconds) ms"

    function Tree-Memory([int]$RootPid) {
        $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId; $ids = @($RootPid)
        do { $n = $ids.Count; foreach ($q in $all) { if ($ids -contains $q.ParentProcessId -and $ids -notcontains $q.ProcessId) { $ids += $q.ProcessId } } } while ($ids.Count -ne $n)
        $priv = 0; $ws = 0
        foreach ($i in $ids) { $pr = Get-Process -Id $i -ErrorAction SilentlyContinue; if ($pr) { $priv += $pr.PrivateMemorySize64; $ws += $pr.WorkingSet64 } }
        [pscustomobject]@{ Private = [int]($priv / 1MB); WorkingSet = [int]($ws / 1MB); Count = $ids.Count }
    }
    Start-Sleep 10
    $m = Tree-Memory $p.Id
    Say "空书架 10 秒后内存（含 WebView2 子进程 $($m.Count) 个）：私有 $($m.Private) MB，工作集 $($m.WorkingSet) MB"

    # 手动试用期间每 0.5 秒记一次内存，取峰值
    $peakFile = Join-Path $env:TEMP 'duibao-peak.txt'
    Remove-Item $peakFile -ErrorAction SilentlyContinue
    $sampler = Start-Job -ArgumentList $p.Id, $peakFile -ScriptBlock {
        param($rootPid, $out)
        $peakP = 0; $peakW = 0
        while ($true) {
            $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId; $ids = @($rootPid)
            do { $n = $ids.Count; foreach ($q in $all) { if ($ids -contains $q.ParentProcessId -and $ids -notcontains $q.ProcessId) { $ids += $q.ProcessId } } } while ($ids.Count -ne $n)
            $priv = 0; $ws = 0
            foreach ($i in $ids) { $pr = Get-Process -Id $i -ErrorAction SilentlyContinue; if ($pr) { $priv += $pr.PrivateMemorySize64; $ws += $pr.WorkingSet64 } }
            if ($priv -gt $peakP) { $peakP = $priv }; if ($ws -gt $peakW) { $peakW = $ws }
            "$([int]($peakP/1MB)) $([int]($peakW/1MB))" | Set-Content $out
            Start-Sleep -Milliseconds 500
        }
    }

    Write-Host "`n现在去读报窗口里按 README.txt 手动试一遍。试完回到这里。"
    Read-Host '试完后按 Enter（脚本会记录结果，然后关闭读报并卸载）' | Out-Null
    $m = Tree-Memory $p.Id
    Say "试用结束时内存：私有 $($m.Private) MB，工作集 $($m.WorkingSet) MB"
    if (Test-Path $peakFile) { $pk = (Get-Content $peakFile) -split ' '; Say "试用期间内存峰值：私有 $($pk[0]) MB，工作集 $($pk[1]) MB" }
    Stop-Job $sampler; Remove-Job $sampler -Force

    Ask '首次打开书架是空的，并有「欢迎使用读报」的图文引导吗'
    Ask '导入虚构 PDF 时，顶部有进度文字（识别第几页 / 正在排版 / 正在保存）吗'
    Ask '导入完成后书架出现了 2030 年 11 月 13 日这一期，共 4 篇文章吗'
    Ask '能打开文章阅读，选中文字后出现颜色工具条，划线后文字有颜色吗'
    Ask '「翻译」按钮是灰色的吗（没有配置 AI）'
    Ask '设置导出文件夹并导出后，那个文件夹里出现了 .md 文件吗'
    Ask '书架右上角的「关于」能打开，点「查看许可证」能看到文字吗'
    Ask '还有什么不对劲的地方吗（没有就写 无）'

    Get-Process duibao -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep 1
    Start-Process $uninstall -ArgumentList '/S' -Wait
    Start-Sleep 2
    Say "卸载后安装目录还在吗：$(Test-Path $dir)   （应为 False）"
    Say "卸载后资料库还在吗：$(Test-Path -LiteralPath $lib)   （导入过就应为 True：卸载不删资料库）"
    Say "卸载后开始菜单/桌面快捷方式残留：$(@(Get-ChildItem -Path ([Environment]::GetFolderPath('Programs')), ([Environment]::GetFolderPath('Desktop')) -Filter '*duibao*' -ErrorAction SilentlyContinue).Count) 个（应为 0）"
    Say '验证完成。请把本文件夹里的 result.txt 带回来。'
} catch {
    Say "脚本出错：$($_.Exception.Message)"
    Say "位置：$($_.InvocationInfo.PositionMessage)"
}
