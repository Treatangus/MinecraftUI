#requires -Version 5.1
<#
.SYNOPSIS
检查框架、Gallery 与独立使用方。-All 构建 Windows x64 和 Android arm64，模拟器包需单独指定。
.EXAMPLE
.\scripts\Check.ps1 -Offline
.EXAMPLE
.\scripts\Check.ps1 -Offline -All
#>
[CmdletBinding()]
param(
    [switch]$Offline, [switch]$All, [switch]$Doctor,
    [switch]$Core, [switch]$Docs, [switch]$WriteTree, [switch]$Gpu, [switch]$Profile,
    [switch]$Windows, [switch]$Android, [switch]$Emulator, [switch]$DeviceTests
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$local = Join-Path $root '.ainqh'
$target = Join-Path $root 'target'
$extra = @()
if ($Offline) { $extra += '--offline' }

# 运行指定检查程序，失败时保留退出码。
function Invoke-ProjectCommand {
    param([string]$Program, [string[]]$Arguments)
    Write-Host ("`n> {0} {1}" -f (Split-Path -Leaf $Program), ($Arguments -join ' '))
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}

# 使用锁定依赖和当前离线选项运行 Cargo。
function Invoke-CargoCheck {
    Invoke-ProjectCommand 'cargo' (@($args) + @('--locked') + $extra)
}

# 通过项目 Ainqh 执行选定平台的构建。
function Invoke-PlatformBuild([string[]]$Options) {
    # 只执行构建。关闭独立日志窗口，避免 CI 重定向的管道被子进程长期占用。
    Invoke-ProjectCommand (Join-Path $PSScriptRoot 'Invoke-Ainqh.ps1') (@('build', '--no-log-window') + $Options + $extra + @('--trust-scripts'))
}

# 从 APK 中逐架构校对 JNI 导出和入口。
function Test-AndroidExports([string]$Apk, [string]$Library, [string[]]$Abis, [string]$Ndk) {
    # 检查 APK 内的最终动态库，避免链接裁剪或包名改动后启动才暴露缺失的入口。
    $nm = Join-Path $Ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-nm.exe'
    $native = Get-Content -Encoding UTF8 -Raw -LiteralPath 'include/src/platform/android/kotlin/Native.kt'
    $exports = @('JNI_OnLoad') + @([regex]::Matches($native, 'external\s+fun\s+(\w+)\s*\(') | ForEach-Object {
        'Java_dev_minecraftui_android_Native_' + $_.Groups[1].Value
    })
    if ($exports.Count -lt 2) { throw 'Native.kt declares no JNI methods' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($Apk)
    try {
        # 默认字体已经随原生库嵌入。校验两份随包声明的真实内容，避免以后误打包整套字体。
        foreach ($notice in 'OFL.txt','mcui-icons-MIT.txt') {
            $entry = $zip.GetEntry("assets/$notice")
            if (!$entry) { throw "Missing notice $notice" }
            $stream = $entry.Open()
            try {
                $hash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
                if ($hash -ne (Get-FileHash -LiteralPath "assets/licenses/$notice").Hash) {
                    throw "Mismatched notice $notice"
                }
            } finally {
                $stream.Dispose()
            }
        }
        foreach ($font in Get-ChildItem -LiteralPath 'assets/fonts' -File) {
            if ($zip.GetEntry("assets/$($font.Name)")) { throw "Bundled font twice $($font.Name)" }
        }
        foreach ($abi in $Abis) {
            $name = "lib/$abi/lib$Library.so"
            $file = $zip.GetEntry($name)
            if (!$file) { throw "Missing $name" }
            $process = [Diagnostics.Process]::new()
            $process.StartInfo.FileName = $nm
            $process.StartInfo.Arguments = '--dynamic --defined-only -'
            $process.StartInfo.UseShellExecute = $false
            $process.StartInfo.CreateNoWindow = $true
            $process.StartInfo.RedirectStandardInput = $true
            $process.StartInfo.RedirectStandardOutput = $true
            $stream = $file.Open()
            try {
                if (!$process.Start()) { throw "Cannot start $nm" }
                $symbols = $process.StandardOutput.ReadToEndAsync()
                $stream.CopyTo($process.StandardInput.BaseStream)
                $process.StandardInput.Close()
                $process.WaitForExit()
                if ($process.ExitCode) { throw "Cannot read dynamic exports in $name" }
                $actual = $symbols.Result -split '\r?\n' | ForEach-Object { ($_ -split '\s+')[-1] }
                foreach ($symbol in $exports) {
                    if ($actual -cnotcontains $symbol) { throw "$name does not export $symbol" }
                }
                Write-Host "$name verified $($exports.Count) JNI exports"
            } finally {
                $stream.Dispose()
                $process.Dispose()
            }
        }
    } finally {
        $zip.Dispose()
    }
}

# 检查签名、对齐、应用版本、ABI 和原生接口。
function Test-AndroidPackage([string]$Variant) {
    $file = Join-Path $local "out/android/$Variant/app/apk/app-$Variant.apk"
    $tools = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $local 'toolchain.local.json') | ConvertFrom-Json
    $commands = $tools.commands
    Invoke-ProjectCommand $commands.java @('-jar', $tools.values.apksigner_jar, 'verify', '--verbose', '--print-certs', $file)
    Invoke-ProjectCommand $commands.zipalign @('-c', '-P', '16', '4', $file)
    $info = & $commands.aapt2 dump badging $file
    if ($LASTEXITCODE -ne 0) { throw "Cannot read APK metadata for $Variant" }
    # aapt2 新版输出 minSdkVersion，部分旧版输出 sdkVersion。只规范字段名，仍严格比较数值。
    $info = $info | ForEach-Object { $_.Trim() -creplace '^sdkVersion:', 'minSdkVersion:' }
    $project = Get-Content -Raw -Encoding UTF8 -LiteralPath 'ainqh.json' | ConvertFrom-Json
    $package = $project.modules.app.android
    $abis = $project.variants.$Variant.abis
    if (!$abis) { $abis = $package.abis }
    # Android 显示主次版本，Cargo 使用完整的三段版本号。
    $version = [regex]::Match((Get-Content -LiteralPath 'Cargo.toml' -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    $displayVersion = $package.version_name -replace '^(\d+\.\d+)$', '$1.0'
    if (!$version -or $version -ne $displayVersion) { throw 'Cargo and Android release versions differ.' }
    $expected = @(
        "package: name='$($package.namespace)$($project.variants.$Variant.application_id_suffix)' versionCode='$($package.version_code)' versionName='$($package.version_name)'",
        "minSdkVersion:'$($package.min_sdk)'",
        "targetSdkVersion:'$($package.target_sdk)'",
        "native-code: '$($abis -join "' '")'"
    )
    foreach ($prefix in $expected) {
        $line = $info | Where-Object { $_.StartsWith($prefix) } | Select-Object -First 1
        if (!$line -or ($prefix.StartsWith('native-code') -and $line.Trim() -ne $prefix)) {
            throw "APK metadata mismatch, expected $prefix"
        }
        Write-Host $line
    }
    Test-AndroidExports $file $project.modules.app.rust.library $abis $tools.values.android_ndk
    Get-FileHash -Algorithm SHA256 -LiteralPath $file
}

# 分别记录 Gallery 的绘制耗时和峰值工作集。
function Invoke-Profile {
    # 使用 Cargo 报告的可执行文件，峰值不计编译器及 Cargo 进程。
    $mode = @('cpu')
    if ($All -or $Gpu) { $mode += 'gpu' }
    $options = @('build', '--release', '--locked', '-p', 'minecraftui-gallery', '--bin', 'minecraftui-profile',
        '--message-format=json-render-diagnostics') + $extra
    $program = & cargo @options | ForEach-Object {
        $message = $_ | ConvertFrom-Json
        if ($message.target.name -eq 'minecraftui-profile' -and $message.executable) { $message.executable }
    }
    if ($LASTEXITCODE -ne 0 -or !$program) { throw 'Cannot build Gallery profile' }
    foreach ($path in $mode) {
        $process = [Diagnostics.Process]::new()
        try {
            $process.StartInfo.FileName = $program
            if ($path -eq 'gpu') { $process.StartInfo.Arguments = '--gpu' }
            $process.StartInfo.UseShellExecute = $false
            $process.StartInfo.CreateNoWindow = $true
            $process.StartInfo.RedirectStandardOutput = $true
            $process.StartInfo.RedirectStandardError = $true
            if (!$process.Start()) { throw 'Cannot start Gallery profile' }
            $output = $process.StandardOutput.ReadToEndAsync()
            $errors = $process.StandardError.ReadToEndAsync()
            $peak = 0L
            while (!$process.WaitForExit(50)) {
                $process.Refresh()
                try { $peak = [Math]::Max($peak, $process.PeakWorkingSet64) }
                catch { if (!$process.HasExited) { throw } }
            }
            Write-Host $errors.Result.TrimEnd()
            Write-Host $output.Result.TrimEnd()
            if ($process.ExitCode) { throw "Gallery $path profile failed ($($process.ExitCode))" }
            Write-Host "mode=$path peak_working_set_bytes=$peak"
        } finally {
            $process.Dispose()
        }
    }
}

$original = @{}
# 暂存原环境值，统一在检查结束后恢复。
function Set-CheckEnvironment([string]$Name, [string]$Value) {
    $original[$Name] = [Environment]::GetEnvironmentVariable($Name, 'Process')
    [Environment]::SetEnvironmentVariable($Name, $Value, 'Process')
}

Push-Location -LiteralPath $root
try {
    # 用项目已有的离线缓存。外部工具链通过环境变量指定，结束后还原。
    $settings = Join-Path $local 'toolchain.local.json'
    $prior = if (Test-Path -LiteralPath $settings) {
        (Get-Content -LiteralPath $settings -Raw -Encoding UTF8 | ConvertFrom-Json).values
    }
    $rustup = Get-Command rustup -ErrorAction SilentlyContinue
    $homes = @(
        $env:MINECRAFTUI_RUSTUP_HOME
        $env:RUSTUP_HOME
        $prior.cargo_rustup_home
        (Join-Path $HOME '.rustup')
        if ($rustup) { Join-Path (Split-Path -Parent $rustup.Source) '../../.rustup' }
    )
    $homePath = $homes | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Container) } | Select-Object -First 1
    if ($homePath) { Set-CheckEnvironment 'RUSTUP_HOME' (Resolve-Path -LiteralPath $homePath).Path }
    $mirror = Join-Path $local 'mirror-cargo'
    if ($env:MINECRAFTUI_CARGO_HOME) {
        Set-CheckEnvironment 'CARGO_HOME' (Resolve-Path -LiteralPath $env:MINECRAFTUI_CARGO_HOME).Path
    } elseif ($Offline -and (Test-Path -LiteralPath (Join-Path $mirror 'config.toml'))) {
        Set-CheckEnvironment 'CARGO_HOME' $mirror
    }
    $skia = Join-Path $local 'skia-cache'
    if ($Offline) {
        Set-CheckEnvironment 'CARGO_NET_OFFLINE' 'true'
        if (!$env:SKIA_BINARIES_URL -and (Test-Path -LiteralPath $skia -PathType Container)) {
            Set-CheckEnvironment 'SKIA_BINARIES_URL' ('file://' + $skia.Replace('\', '/') + '/{tag}/skia-binaries-{key}.tar.gz')
        }
    }
    if (!$env:CARGO_TARGET_DIR) { Set-CheckEnvironment 'CARGO_TARGET_DIR' $target }
    if (!$All -and !$Doctor -and !$Core -and !$Docs -and !$WriteTree -and !$Gpu -and !$Profile -and !$Windows -and !$Android -and !$Emulator -and !$DeviceTests) {
        $Core = $Docs = $true
    }
    if ($All -or $Doctor) {
        Invoke-ProjectCommand 'cargo' @('--version')
        Invoke-ProjectCommand 'rustc' @('--version')
        if ($rustup) { Invoke-ProjectCommand 'rustup' @('target','list','--installed') }
        Invoke-ProjectCommand 'node' @('--version')
        if (Test-Path -LiteralPath $skia) {
            Get-ChildItem -LiteralPath $skia -Recurse -File -Filter '*.tar.gz' | ForEach-Object { Write-Host $_.Name }
        }
    }
    if ($All -or $Core) {
        Invoke-ProjectCommand 'cargo' @('fmt','--all','--','--check')
        $lints = @('--','-D','warnings','-D','unreachable-pub','-D','clippy::redundant_clone')
        Invoke-ProjectCommand 'cargo' (@('clippy','--workspace','--all-targets','--locked') + $extra + $lints)
        Invoke-CargoCheck test --workspace --no-fail-fast
        & (Join-Path $PSScriptRoot 'Test-Consumer.ps1') -Offline:$Offline
    }
    if ($WriteTree -or $All -or $Docs) {
        $options = @('scripts/Check-Structure.mjs')
        if ($WriteTree) { $options += '--write-tree' }
        Invoke-ProjectCommand 'node' $options
    }
    if ($All -or $Docs) {
        Invoke-ProjectCommand 'node' (@('scripts/Generate-Api.mjs') + $extra)
    }
    if ($All -or $Gpu) {
        Invoke-ProjectCommand 'cargo' (@('test','-p','minecraftui-renderer','--locked') + $extra + @('--','--include-ignored'))
    }
    if ($All -or $Profile) {
        Invoke-Profile
    }
    if ($All -or $Windows) {
        $null = New-Item -ItemType Directory -Path $target -Force
        $config = Join-Path $target 'ainqh-release.json'
        [IO.File]::WriteAllText($config, '{"profile":"release"}', [Text.UTF8Encoding]::new($false))
        Invoke-PlatformBuild @('--target', 'windows', '--args-file', $config)
        $exe = Get-Item -LiteralPath (Join-Path $local 'work/rust/target/release/minecraftUI.exe')
        $release = (Get-Content -LiteralPath 'ainqh.json' -Raw -Encoding UTF8 | ConvertFrom-Json).modules.app.android
        $expected = $release.version_name -replace '^(\d+\.\d+)$', '$1.0'
        if ($exe.VersionInfo.ProductVersion -ne $release.version_name -or $exe.VersionInfo.FileVersion -ne $expected) {
            throw 'Windows version resource differs from the configured application version.'
        }
        Write-Host "Windows $($exe.VersionInfo.ProductVersion) / $($exe.VersionInfo.FileVersion)"
    }
    if ($All -or $Android) {
        Invoke-PlatformBuild @('--target', 'android', '--variant', 'release')
        Test-AndroidPackage 'release'
    }
    # x86_64 模拟器和回归包只在明确指定时构建。
    if ($Emulator) {
        Invoke-PlatformBuild @('--target', 'android', '--variant', 'emulator')
        Test-AndroidPackage 'emulator'
    }
    if ($DeviceTests) {
        Invoke-PlatformBuild @('--target', 'android', '--variant', 'checks')
        Test-AndroidPackage 'checks'
    }
} finally {
    foreach ($name in $original.Keys) {
        [Environment]::SetEnvironmentVariable($name, $original[$name], 'Process')
    }
    Pop-Location
}
