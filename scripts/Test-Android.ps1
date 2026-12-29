#requires -Version 5.1
<#
.SYNOPSIS
真机直接检查 Gallery 的 Vulkan 窗口。模拟器使用隔离的 checks 包进行自动化回归。
.EXAMPLE
.\scripts\Check.ps1 -Offline -Android
.\scripts\Test-Android.ps1 -Serial $phoneSerial -Phone -Install
.EXAMPLE
.\scripts\Check.ps1 -Offline -DeviceTests
.\scripts\Test-Android.ps1 -Serial emulator-5554 -Install
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9][a-zA-Z0-9._:-]*$')][string]$Serial,
    [switch]$Phone,
    [switch]$Install
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$local = Join-Path $root '.ainqh'
$tools = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $local 'toolchain.local.json') | ConvertFrom-Json
$adb = Join-Path $tools.values.android_sdk 'platform-tools\adb.exe'

# 在指定序列号的设备上执行 adb 命令。
function Invoke-TestDevice {
    $result = & $adb -s $Serial @args
    if ($LASTEXITCODE -ne 0) { throw "ADB failed ($LASTEXITCODE) $result" }
    $result
}

if ((Invoke-TestDevice get-state) -ne 'device') { throw 'Device unavailable or unauthorized' }
$emulator = [string](Invoke-TestDevice shell getprop ro.kernel.qemu) -eq '1'
if ($Phone -and ($emulator -or $Serial -match '^emulator-')) { throw 'Expected a physical phone' }
if (!$Phone -and (!$emulator -or $Serial -notmatch '^emulator-[0-9]+$')) {
    throw 'Expected an emulator. To test a physical Android device specify -Phone.'
}

$package = 'dev.minecraftui.gallery'
$variant = if ($Phone) { 'release' } else { 'checks' }
if (!$Phone) { $package += '.checks' }
if ($Install) {
    $apk = Join-Path $local "out/android/$variant/app/apk/app-$variant.apk"
    $info = & $tools.commands.aapt2 dump badging $apk
    if ($LASTEXITCODE -ne 0 -or !($info -match ("^package: name='" + [regex]::Escape($package) + "' "))) {
        throw "Expected the $variant APK for $package"
    }
    $abi = [string](Invoke-TestDevice shell getprop ro.product.cpu.abi)
    if (!$abi -or !($info -match ("^native-code: .*'" + [regex]::Escape($abi) + "'"))) {
        throw "APK does not contain the selected ABI $abi"
    }
    Invoke-TestDevice install -r $apk
}

# 读取目标窗口实际使用的渲染方式。
function Get-ActiveRenderer {
    # 同一个进程可有多个 Activity。只接受当前仍处于 resumed 状态的窗口，不按输出顺序猜测。
    $lines = Invoke-TestDevice shell dumpsys activity 'dev.minecraftui.gallery/.MainActivity' |
        Where-Object { $_ -match '^\s*(ACTIVITY |MinecraftUI mode=|mResumed=)' }
    $reports = @(foreach ($item in (($lines -join [char]10) -split '(?m)^\s*ACTIVITY ')) {
        if ($item -notmatch '^dev\.minecraftui\.gallery/' -or $item -notmatch '(?m)^\s*mResumed=true\b') { continue }
        if ($item -match '(?m)^\s*(MinecraftUI mode=.+)$') { $Matches[1].Trim() }
    })
    if ($reports.Count -gt 1) { throw 'Multiple Gallery windows are resumed. Keep one foreground window for this check.' }
    if ($reports.Count -eq 1) { return $reports[0] }
}

if ($Phone) {
    # 复用正在显示的 Gallery，未启动时再打开。只查询诊断，不模拟输入。
    $status = Get-ActiveRenderer
    if (!$status) {
        Invoke-TestDevice shell am start -W --activity-single-top -n "$package/.MainActivity"
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    while ([DateTime]::UtcNow -lt $deadline -and (!$status -or $status -notmatch 'cpu=[1-9]|vulkan=[1-9]|issue=(?!none)')) {
        Start-Sleep -Milliseconds 300
        $status = Get-ActiveRenderer
    }
    if (!$status) { throw 'No foreground frame report. Unlock the phone and verify that Gallery 1.0 or later is running.' }
    Write-Output $status
    if ($status -notmatch 'cpu=0 vulkan=[1-9][0-9]* reused=[0-9]+ issue=none adapter=.+\(Vulkan ') {
        throw 'No confirmed Vulkan submission, or CPU fallback occurred. Inspect the window report.'
    }
    return
}

$runner = "$package/dev.minecraftui.gallery.WindowChecks"
$output = Invoke-TestDevice shell am instrument -w -r $runner
$output
if (!($output -match 'MinecraftUI device checks passed') -or !($output -match '^INSTRUMENTATION_CODE: -1')) {
    throw 'Android checks failed'
}
foreach ($mode in 'Cpu','Gpu','Auto') {
    if (!($output -cmatch "^ImageReader pairs=5 mode=$mode ")) { throw "No verified frame report for $mode" }
}
