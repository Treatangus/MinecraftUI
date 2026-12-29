#requires -Version 5.1
[CmdletBinding()]
param([switch]$Offline)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$probe = Join-Path $root 'target\standalone-consumer'
$bin = Join-Path $probe 'src\bin'
$extra = @()
if ($Offline) { $extra += '--offline' }

# 在独立消费工程中运行 Cargo 并传播失败。
function Invoke-CheckedCargo {
    & cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo failed ($LASTEXITCODE)" }
}

Push-Location -LiteralPath $root
try {
    # 以独立工作区验证普通应用、旧项目和自定义宿主，防止误用框架内部依赖。
    $null = New-Item -ItemType Directory -Force -Path $bin
    $manifest = Join-Path $probe 'Cargo.toml'
    $cargo = @"
[workspace]

[package]
name = "minecraftui-consumer"
version = "0.0.0"
edition = "2024"
publish = false

[features]
guide = ["minecraftui/platform"]
inspector = ["minecraftui/inspector"]

[dependencies]
minecraftui = { path = "../../include", default-features = false }
"@
    [IO.File]::WriteAllText($manifest, $cargo, [Text.UTF8Encoding]::new($false))
    Copy-Item -LiteralPath 'tools\consumer\custom_host.rs' -Destination (Join-Path $bin 'host.rs') -Force
    Copy-Item -LiteralPath 'tools\consumer\navigation.rs' -Destination (Join-Path $bin 'navigation.rs') -Force
    $legacy = Join-Path $bin 'migrated.rs'
    Copy-Item -LiteralPath 'tools\consumer\quickstart.rs' -Destination (Join-Path $bin 'new.rs') -Force
    Copy-Item -LiteralPath 'tools\migrate\tests\fixtures\gallery-v04.rs.txt' -Destination $legacy -Force
    $before = (Get-FileHash -LiteralPath $legacy).Hash
    Invoke-CheckedCargo run --locked @extra -p minecraftui-migrate '--' --check --from-0.4 $legacy
    if ((Get-FileHash -LiteralPath $legacy).Hash -ne $before) { throw 'Read-only migration changed its source.' }
    Invoke-CheckedCargo run --locked @extra -p minecraftui-migrate '--' --apply --from-0.4 --test-tags $legacy
    if ((Get-FileHash -LiteralPath $legacy).Hash -eq $before) { throw 'The migration applied no edits.' }
    $tree = Invoke-CheckedCargo tree @extra --manifest-path $manifest --prefix none
    if ($tree -match '^(minecraftui-renderer|skia-safe|winit|minecraftui-gallery) ') {
        throw 'A headless application pulled in a native backend.'
    }
    foreach ($sample in 'new','migrated','host','navigation') {
        Invoke-CheckedCargo run @extra --manifest-path $manifest --bin $sample
    }

    Copy-Item -LiteralPath 'tools\consumer\inspector.rs' -Destination (Join-Path $bin 'inspector.rs') -Force
    Invoke-CheckedCargo run @extra --manifest-path $manifest --features inspector --bin inspector

    # 用独立工程从读者视角编译文档原文。桌面启动示例只编译，普通示例同时运行。
    $manual = @"
#![cfg(feature = "guide")]
#[doc = include_str!("../../../README.md")]
pub mod readme {}
#[doc = include_str!("../../../docs/guide.md")]
pub mod views {}
#[doc = include_str!("../../../docs/MIGRATION.md")]
pub mod migration {}
#[doc = include_str!("../../../CONTRIBUTING.md")]
pub mod standards {}
"@
    [IO.File]::WriteAllText((Join-Path $probe 'src\lib.rs'), $manual, [Text.UTF8Encoding]::new($false))
    # Windows 虚拟临时目录可能无法链接独立的 no_run 可执行文件，使用当前构建目录。
    $temp = Join-Path $probe 'tmp'
    $null = New-Item -ItemType Directory -Force -Path $temp
    $oldTemp, $oldTmp = $env:TEMP, $env:TMP
    try {
        $env:TEMP = $env:TMP = $temp
        Invoke-CheckedCargo test @extra --manifest-path $manifest --features guide --doc
    } finally {
        $env:TEMP, $env:TMP = $oldTemp, $oldTmp
    }

    # 单独的清单只依赖通用核心，检查依赖方向并运行实际自绘命令。
    $element = Join-Path $probe 'element'
    $null = New-Item -ItemType Directory -Force -Path (Join-Path $element 'src')
    $manifest = Join-Path $element 'Cargo.toml'
    $cargo = @"
[workspace]

[package]
name = "element-consumer"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
minecraftui-runtime = { path = "../../../core/runtime" }
"@
    [IO.File]::WriteAllText($manifest, $cargo, [Text.UTF8Encoding]::new($false))
    Copy-Item -LiteralPath 'tools\consumer\element.rs' -Destination (Join-Path $element 'src\main.rs') -Force
    $tree = Invoke-CheckedCargo tree @extra --manifest-path $manifest --prefix none
    if ($tree -match '^(minecraftui(?!-runtime )|skia-safe)') { throw 'The pure core has a reverse dependency.' }
    Invoke-CheckedCargo run @extra --manifest-path $manifest
} finally {
    Pop-Location
}
