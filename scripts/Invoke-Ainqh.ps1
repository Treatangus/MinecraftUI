#requires -Version 5.1

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot

# 从环境变量和本机构建配置解析工具设置。
function Find-Setting($name, $defaults) {
    # 进程环境变量优先于自动查找的工具路径。
    $override = [Environment]::GetEnvironmentVariable($name, 'Process')
    if ($override) {
        return (Resolve-Path -LiteralPath $override).Path
    }
    foreach ($candidate in $defaults) {
        if ($candidate -and (Test-Path -LiteralPath $candidate)) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    throw "Set $name to the path of the installed tool."
}

# 选择含指定工具的可用 SDK 版本。
function Find-SdkVersion($directory, $requiredFile, $prefix = '', $major = 0) {
    # 只有包含所需文件的已安装版本才参与选择。
    $installed = Get-ChildItem -LiteralPath $directory -Directory | Where-Object {
        $_.Name.StartsWith($prefix) -and
        $_.Name.Substring($prefix.Length) -match '^\d+(\.\d+){0,3}$' -and
        (!$major -or ($_.Name.Substring($prefix.Length) -split '\.')[0] -eq "$major") -and
        (Test-Path -LiteralPath (Join-Path $_.FullName $requiredFile))
    }
    $selected = $installed | Sort-Object {
        $version = $_.Name.Substring($prefix.Length)
        [version]$(if ($version.Contains('.')) { $version } else { "$version.0" })
    } -Descending | Select-Object -First 1
    if (-not $selected) {
        throw "Could not locate $requiredFile in $directory."
    }
    return $selected.FullName
}

# 验证工具是否存在并返回路径。
function Get-ToolPath($directory, $name) {
    $path = Join-Path $directory $name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Required tool file missing at $path."
    }
    return $path
}

# 为本次编译导入 MSVC 工具链环境。
function Import-MsvcEnvironment($vcvars, $environment) {
    # 在子进程初始化 MSVC，收集交给构建器的环境变更。
    $startup = [Diagnostics.ProcessStartInfo]::new()
    $startup.FileName = $env:ComSpec
    $startup.Arguments = '/d /s /c ""{0}" >nul && set"' -f $vcvars
    $startup.UseShellExecute = $false
    $startup.CreateNoWindow = $true
    $startup.RedirectStandardOutput = $true
    $msvc = [Diagnostics.Process]::Start($startup)
    try {
        $settings = $msvc.StandardOutput.ReadToEnd()
        $msvc.WaitForExit()
        if ($msvc.ExitCode -ne 0) {
            throw "Visual Studio setup failed with exit code $($msvc.ExitCode)."
        }
    } finally {
        $msvc.Dispose()
    }
    foreach ($line in ($settings -split '\r?\n')) {
        if ($line -match '^([^=]+)=(.*)$') {
            $name = $Matches[1]
            $value = $Matches[2]
            if ([Environment]::GetEnvironmentVariable($name, 'Process') -cne $value) {
                $environment[$name] = $value
            }
        }
    }
}

# 优先本项目的构建器。机器路径只存在于环境变量与 .ainqh 下的本地文件。
$parent = Split-Path -Parent $projectRoot
$ainqh = Find-Setting 'MINECRAFTUI_AINQH' @(
    (Join-Path $projectRoot 'ainqh.exe')
    (Join-Path $projectRoot '.ainqh\bin\ainqh.exe')
    (Join-Path $parent 'Ainqh-0.6.0\ainqh.exe')
    (Get-Command ainqh.exe -ErrorAction SilentlyContinue).Source
)
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$vcvars = Find-Setting 'MINECRAFTUI_VCVARS' @(
    if ($env:VSINSTALLDIR) { Join-Path $env:VSINSTALLDIR 'VC\Auxiliary\Build\vcvars64.bat' }
    if (Test-Path -LiteralPath $vswhere) {
        & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Auxiliary\Build\vcvars64.bat'
    }
)
$configDirectory = Join-Path $projectRoot '.ainqh'
$null = New-Item -ItemType Directory -Path $configDirectory -Force
$androidTools = Join-Path $configDirectory 'toolchain.local.json'
$prior = if (Test-Path -LiteralPath $androidTools) {
    (Get-Content -Raw -Encoding UTF8 -LiteralPath $androidTools | ConvertFrom-Json).values
}
$rustup = Find-Setting 'MINECRAFTUI_RUSTUP_HOME' @(
    $env:RUSTUP_HOME
    $prior.cargo_rustup_home
    (Join-Path $HOME '.rustup')
    $rustupCommand = Get-Command rustup.exe -ErrorAction SilentlyContinue
    if ($rustupCommand) { Join-Path (Split-Path -Parent $rustupCommand.Source) '..\..\.rustup' }
)
$rustToolchain = Find-Setting 'MINECRAFTUI_RUST_TOOLCHAIN' @(
    (Join-Path $rustup 'toolchains\stable-x86_64-pc-windows-msvc')
)
$commands = @{ cargo = Get-ToolPath $rustToolchain 'bin\cargo.exe' }
$values = @{
    cargo_rustc = Get-ToolPath $rustToolchain 'bin\rustc.exe'
    cargo_rustdoc = Get-ToolPath $rustToolchain 'bin\rustdoc.exe'
    cargo_rustup_home = $rustup
}
$buildEnvironment = @{ RUSTUP_HOME = $rustup }
$config = Join-Path $configDirectory 'toolchain.windows.local.json'
$toolPaths = @((Split-Path -Parent $commands.cargo))

# Windows 构建无需安装 Android SDK、JDK 或 Kotlin。
if ($args -match 'android' -or $args -contains 'bundle' -or $args -contains 'install') {
    $config = $androidTools
    $sdk = Find-Setting 'MINECRAFTUI_ANDROID_SDK' @(
        $env:ANDROID_HOME
        $env:ANDROID_SDK_ROOT
        $prior.android_sdk
        (Join-Path $env:LOCALAPPDATA 'Android\Sdk')
        $adbCommand = Get-Command adb.exe -ErrorAction SilentlyContinue
        if ($adbCommand) {
            $candidate = Split-Path -Parent (Split-Path -Parent $adbCommand.Source)
            if (Test-Path -LiteralPath (Join-Path $candidate 'platforms')) { $candidate }
        }
    )
    $ndk = if ($env:MINECRAFTUI_ANDROID_NDK -or $env:ANDROID_NDK_HOME -or $env:ANDROID_NDK_ROOT) {
        Find-Setting 'MINECRAFTUI_ANDROID_NDK' @($env:ANDROID_NDK_HOME, $env:ANDROID_NDK_ROOT)
    } else {
        Find-SdkVersion (Join-Path $sdk 'ndk') 'toolchains\llvm\prebuilt\windows-x86_64\bin\clang.exe'
    }
    $studioRoots = @(
        $env:ANDROID_STUDIO_HOME
        (Join-Path (Split-Path -Parent $sdk) 'Android Studio')
        (Join-Path $env:ProgramFiles 'Android\Android Studio')
    ) | Where-Object { $_ }
    $jdk = Find-Setting 'MINECRAFTUI_JAVA_HOME' @(
        $env:JAVA_HOME
        foreach ($studio in $studioRoots) { Join-Path $studio 'jbr' }
    )
    $kotlin = Find-Setting 'MINECRAFTUI_KOTLIN_HOME' @(
        $env:KOTLIN_HOME
        if ($prior.kotlin_stdlib) { Split-Path -Parent (Split-Path -Parent $prior.kotlin_stdlib) }
        foreach ($studio in $studioRoots) { Join-Path $studio 'plugins\Kotlin\kotlinc' }
    )
    $project = Get-Content -LiteralPath (Join-Path $projectRoot 'ainqh.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $buildTools = Find-SdkVersion (Join-Path $sdk 'build-tools') 'aapt2.exe'
    $platform = Find-SdkVersion (Join-Path $sdk 'platforms') 'android.jar' 'android-' $project.modules.app.android.compile_sdk
    $kotlinLib = Join-Path $kotlin 'lib'
    # Android Studio 自带的 Kotlin 与其 R8 配套，独立 Kotlin 安装仍可使用 SDK 提供的 D8。
    $studioPlugins = Split-Path -Parent (Split-Path -Parent $kotlin)
    $dexCompiler = Find-Setting 'MINECRAFTUI_D8_JAR' @(
        (Join-Path $studioPlugins 'android\lib\r8.jar')
        (Join-Path $buildTools 'lib\d8.jar')
    )
    $compilerClasspath = foreach ($jar in @(
        'kotlin-compiler.jar', 'kotlin-stdlib.jar', 'kotlin-script-runtime.jar',
        'kotlin-reflect.jar', 'kotlin-daemon.jar', 'kotlinx-coroutines-core-jvm.jar',
        'annotations-13.0.jar'
    )) {
        Get-ToolPath $kotlinLib $jar
    }

    $commands += @{
        java = Get-ToolPath $jdk 'bin\java.exe'
        javac = Get-ToolPath $jdk 'bin\javac.exe'
        keytool = Get-ToolPath $jdk 'bin\keytool.exe'
        jarsigner = Get-ToolPath $jdk 'bin\jarsigner.exe'
        adb = Get-ToolPath $sdk 'platform-tools\adb.exe'
        aapt2 = Get-ToolPath $buildTools 'aapt2.exe'
        aidl = Get-ToolPath $buildTools 'aidl.exe'
        zipalign = Get-ToolPath $buildTools 'zipalign.exe'
    }
    $values += @{
        android_sdk = $sdk
        android_ndk = $ndk
        android_jar = Get-ToolPath $platform 'android.jar'
        framework_aidl = Get-ToolPath $platform 'framework.aidl'
        d8_jar = $dexCompiler
        apksigner_jar = Get-ToolPath $buildTools 'lib\apksigner.jar'
        kotlin_compiler_classpath = @($compilerClasspath)
        kotlin_stdlib = Get-ToolPath $kotlinLib 'kotlin-stdlib.jar'
    }
    if ($env:MINECRAFTUI_BUNDLETOOL) {
        $values.bundletool_jar = Find-Setting 'MINECRAFTUI_BUNDLETOOL' @()
    }

    $buildEnvironment += @{
        ANDROID_HOME = $sdk
        ANDROID_SDK_ROOT = $sdk
        ANDROID_NDK = $ndk
        ANDROID_NDK_HOME = $ndk
        ANDROID_NDK_ROOT = $ndk
        JAVA_HOME = $jdk
    }
    $toolPaths += Split-Path -Parent $commands.java
}

if ($env:MINECRAFTUI_CARGO_HOME) {
    $values.cargo_home = Find-Setting 'MINECRAFTUI_CARGO_HOME' @()
}
if (-not $values.cargo_home) {
    $localCache = Join-Path $projectRoot '.ainqh\mirror-cargo'
    if (Test-Path -LiteralPath (Join-Path $localCache 'config.toml') -PathType Leaf) {
        $values.cargo_home = $localCache
    }
}

$skiaCache = Join-Path $projectRoot '.ainqh\skia-cache'
if ($args -contains '--offline' -and -not $env:SKIA_BINARIES_URL -and (Test-Path -LiteralPath $skiaCache -PathType Container)) {
    $buildEnvironment.SKIA_BINARIES_URL = 'file://' + $skiaCache.Replace('\', '/') + '/{tag}/skia-binaries-{key}.tar.gz'
}
Import-MsvcEnvironment $vcvars $buildEnvironment
$nativePath = if ($buildEnvironment.Path) { $buildEnvironment.Path } else { $env:Path }
$buildEnvironment.Path = ($toolPaths + $nativePath) -join ';'

$configText = @{ commands = $commands; values = $values } | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText($config, $configText, [Text.UTF8Encoding]::new($false))

$originalEnvironment = @{}
try {
    # 构建完成后恢复调用者的环境，避免影响同一终端里的其他项目。
    foreach ($name in $buildEnvironment.Keys) {
        $originalEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $buildEnvironment[$name], 'Process')
    }
    & $ainqh --root $projectRoot --tools $config @args
    $ainqhExitCode = $LASTEXITCODE
} finally {
    foreach ($name in $originalEnvironment.Keys) {
        [Environment]::SetEnvironmentVariable($name, $originalEnvironment[$name], 'Process')
    }
}
exit $ainqhExitCode
