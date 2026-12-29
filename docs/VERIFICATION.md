# MinecraftUI 1.2 构建与验证

[接入说明](../README.md) · [渲染选项](guide.md#选择渲染和提交方式) · [迁移说明](MIGRATION.md) · [代码规范](../CONTRIBUTING.md)

## 复现环境

使用 Rust 2024 稳定工具链、Node.js 和 PowerShell。Windows 需要 MSVC 与 Windows SDK。Android 构建使用[项目 Ainqh](../scripts/Invoke-Ainqh.ps1)，还需 Android SDK、NDK、JDK、Kotlin 及 Rust 对应目标。查看 [ainqh.json](../ainqh.json) 中的 SDK、ABI 和源集。离线构建要求本地已有依赖和对应架构的 Skia 缓存。工具路径与证书保留在本机。

```powershell
.\scripts\Check.ps1 -Offline -Doctor
.\scripts\Check.ps1 -Offline -WriteTree
.\scripts\Check.ps1 -Offline
.\scripts\Check.ps1 -Offline -All
```

仅在目录发生变化时执行 `-WriteTree`。常规检查包括格式、Clippy、工作区用例、独立消费工程、分层和 API 文档。`-All` 还会运行 GPU 用例和性能采样，平台构建只包括 Windows x64 与 Android arm64。可按需单独指定 `-Gpu`、`-Profile`、`-Windows` 或 `-Android`。构建命令不安装应用。

## 单行和多行文本框焦点

- Ainqh 的 Android arm64 Release 构建通过，已核对 APK 签名、16 KiB 对齐和 Gallery 中英文说明。
- [编辑回归用例](../include/tests/editing.rs)在 Windows x64 上运行通过，并通过 Android arm64 的 `cargo check`。用例覆盖 `MinecraftTextField` 和 `MinecraftTextArea` 的 Inset、Outlined 和 Plain 三种外观。获得焦点后的 0、500、1000 毫秒，除光标显隐外，绘制命令与未聚焦时相同。
- 本次未在模拟器或真机上运行。真机复核时，在 Gallery 分别点按单行和多行输入框，确认光标闪烁时边框保持原样，再检查文字选区和输入法预编辑下划线。

## Android Gallery 渲染诊断

通过 `.\scripts\Check.ps1 -Offline -Android` 构建 Android arm64 Release。Gallery 在 `ainqh.json` 的 Android 模块中启用 `inspector`。打开顶栏放大镜，选择“帧与渲染”，按[使用说明](guide.md#在手机上查看-gallery-渲染诊断)核对结果。框架的默认特性保持不变。

- **编译和打包**。Ainqh Release 构建通过，已启用 `inspector`。APK 只包含 `arm64-v8a` 的 AArch64 ELF64 原生库。已核对诊断页与悬浮监测文案、签名、16 KiB 对齐和 27 个 JNI 导出。
- **模拟器和真机**。本次未安装或运行应用。普通启动和“Vulkan 直呈”均应优先尝试直呈，成功后 `swapchain` 计数增加，回退时检查 `direct_issue`。以“标准呈现”新建窗口时应看到 `presentation=buffer` 和 `swapchain=0`。还需确认首帧后开始更新、悬浮时能拖动页面、旋转时读数重置以及退出页面后停止连续采样。
- **回归用例**。Windows x64 开启 `inspector` 后，3 项[检查器用例](../include/tests/inspector.rs)和 14 项[编辑用例](../include/tests/editing.rs)运行通过。检查器用例使用模拟帧提交，覆盖后端切换、展开和悬浮交互。

## 1.2 基础重构的编译与自动化检查

| 范围 | 本次结果 |
| --- | --- |
| 1.1 接入 | 从 1.1 提交 `c986266` 提取快速入门、导航、自定义宿主和检查器源码。独立工作区仅依赖新版 `include/`，关闭默认特性，检查器用例单独开启 `inspector`。四项原样运行通过 |
| 工作区 | 发布前默认配置的 Clippy 和 230 项工作区测试通过。基础重构阶段另跑过全特性 Clippy 和 233 项全特性测试，两组用例有重合。两项依赖真实图形设备的用例另行执行 |
| 渲染专项 | 包含真实 GPU 的 14 项检查通过，完成 CPU 与 Vulkan 的 Gallery 性能采样 |
| Windows x64 | Ainqh Release 构建通过，PE 类型 0x8664，产品版本 1.2，文件版本 1.2.0 |
| 文档 | 10 个 Rust 文档用例通过，包含只编译的窗口示例。双语手册校验了 75 个 Gallery 页面、10 个组合示例和 66 个事件签名 |
| Windows Vulkan | Intel Iris Xe Graphics，Vulkan 1.4.323。隐藏 Win32 窗口交换链在不同尺寸下连续直呈通过，核对无像素读回和宿主复制 |
| Android arm64-v8a | Ainqh Release 构建通过，检查版本 1.2、构建号 7、ABI、签名、16 KiB 对齐与 27 个 JNI 导出 |
| iOS | 当前主机为 Windows。未运行 Xcode、iOS 模拟器或设备验证 |

项目默认生成的 Android Gallery APK 使用 Ainqh 调试签名，仅用于本地验证。向 GitHub 发布 APK 前应使用与原公开版一致的签名，并核对证书指纹。离线手册位于 `target/minecraftui-docs/index.html`。

## Android 模拟器

模拟器包不随 `-All` 构建。调整范围前曾分别用 `-Emulator` 和 `-DeviceTests` 生成 x86_64 的 Gallery 包和独立的 `.checks` 回归包，通过包内容检查。本轮没有安装或运行模拟器应用。已配置模拟器和 adb 后可执行下面的命令，替换序列号。`-Install` 会在指定设备上安装测试包。

```powershell
.\scripts\Test-Android.ps1 -Serial emulator-5554 -Install
```

## Android 真机

本轮未在真机上安装或运行。使用已授权的测试机时，可通过 `.\scripts\Test-Android.ps1 -Serial $phoneSerial -Phone -Install` 检查渲染状态。另需核对普通入口与直呈启动项，检查旋转、前后台切换、表面重建、输入法、无障碍操作和文件选择。记录实际 GPU、提交方式、回退原因与画面差异。
