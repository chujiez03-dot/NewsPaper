# 在干净的 Windows 账号或虚拟机里验证安装包：安装 → 检查文件 → 启动并测时间和内存 → 等你手动试用 → 卸载 → 检查残留。
# 用法：powershell -ExecutionPolicy Bypass -File verify-install.ps1 -Installer <安装包.exe>
# 只动当前用户（安装包是按用户安装的，不需要管理员权限）。资料库在「文档\读报资料库」，卸载后应当还在。
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
function Webview2 { (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}','HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv | Select-Object -First 1 }
$lib = Join-Path ([Environment]::GetFolderPath('MyDocuments')) '读报资料库'
"系统：$((Get-CimInstance Win32_OperatingSystem).Caption)  内存 $([math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB,1)) GB  逻辑核 $((Get-CimInstance Win32_Processor).NumberOfLogicalProcessors)"
"WebView2 安装前：$(if (Webview2) { Webview2 } else { '没有' })"
"资料库安装前：$(Test-Path $lib)"

$sw = [Diagnostics.Stopwatch]::StartNew()
Start-Process $Installer -ArgumentList '/S' -Wait
"安装耗时：$([int]$sw.Elapsed.TotalSeconds) 秒"
"WebView2 安装后：$(if (Webview2) { Webview2 } else { '没有' })"

$entry = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' | ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -like '*duibao*' -or $_.DisplayName -like '*读报*' } | Select-Object -First 1
if (-not $entry) { throw '没有找到卸载项，安装可能失败' }
$dir = (Split-Path $entry.UninstallString.Trim('"') -Parent)
"安装目录：$dir"
foreach ($f in 'duibao.exe', 'pdfium.dll', 'ecdict.db', 'licenses\components.json', 'licenses\THIRD-PARTY-RUST.txt', 'licenses\ECDICT-LICENSE.txt') {
    "{0,-34} {1}" -f $f, $(if (Test-Path (Join-Path $dir $f)) { '有' } else { '缺！' })
}
"安装后大小：$([math]::Round((Get-ChildItem $dir -Recurse -File | Measure-Object Length -Sum).Sum/1MB,1)) MB"

$exe = Join-Path $dir 'duibao.exe'
$sw.Restart()
$p = Start-Process $exe -PassThru
while (-not $p.MainWindowHandle -and $sw.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 50; $p.Refresh() }
"启动到出现窗口：$($sw.ElapsedMilliseconds) ms"
Start-Sleep 10
$all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId; $ids = @($p.Id)
do { $n = $ids.Count; foreach ($q in $all) { if ($ids -contains $q.ParentProcessId -and $ids -notcontains $q.ProcessId) { $ids += $q.ProcessId } } } while ($ids.Count -ne $n)
$mem = $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Measure-Object PrivateMemorySize64, WorkingSet64 -Sum
"空书架 10 秒后内存（含 WebView2 子进程 $($ids.Count) 个）：私有 $([int]($mem[0].Sum/1MB)) MB，工作集 $([int]($mem[1].Sum/1MB)) MB"

"`n请在打开的读报里手动试：首次引导 → 导入虚构 PDF → 读一篇文章 → 划线 → 导出（先选导出文件夹）→ 关于页。"
Read-Host '试完后按 Enter 继续卸载（会先关闭读报）' | Out-Null
Get-Process duibao -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1
Start-Process $entry.UninstallString.Trim('"') -ArgumentList '/S' -Wait
Start-Sleep 2
"卸载后安装目录还在吗：$(Test-Path $dir)   （应为 False）"
"卸载后资料库还在吗：$(Test-Path $lib)   （有导入过就应为 True，卸载不删资料库）"
