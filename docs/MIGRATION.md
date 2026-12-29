# 从 1.1 迁移到 1.2

只依赖 `minecraftui`、用 `Ui` 编写页面的应用可以先直接编译。`include/` 仍是主包，公开控件构造器、属性和事件签名沿用 1.1。直接引用底层包、复制过 Android 宿主、或依赖滑块边界行为的项目需要逐项核对。

## 普通应用

```toml
[dependencies]
minecraftui = { path = "../MinecraftUI/include" }
```

`use minecraftui::prelude::*;`、`Application::new`、`ui.button()`、`ui.slider()` 和 `android_main!` 等入口可以继续使用。`platform` 仍为默认特性，`skia` 和 `inspector` 的名称不变。通过 Git 锁定旧提交的应用可以改用 `tag = "v1.2.0"`，也可以先用本地路径联调。

1.1 的窗口快照格式仍为版本 1。可继续使用原来的 `saveable` 键、值类型、导航路由编码和恢复函数。建议用一个历史快照检查重启、页面返回和滚动锚点。未知版本、非法格式和超过 128 KiB 的输入会被拒绝。

## 直接依赖底层包

下表中的包名用于 `Cargo.toml`，Rust 导入路径使用下划线。可以改为依赖主包并从相应模块导入，也可按表中的新包名直接接入核心能力。

| 1.1 包或路径 | 1.2 入口 | 需要调整的内容 |
| --- | --- | --- |
| `minecraftui`，`include/` | [minecraftui](../include/Cargo.toml) | 本地路径不变 |
| `minecraftui-core` | [minecraftui-runtime](../core/runtime/Cargo.toml) 或 `minecraftui::runtime` | 直接引用的前缀改为 `minecraftui_runtime` |
| `minecraftui-controls`，`components/` | [minecraftui-components](../core/components/Cargo.toml) 或 `minecraftui::components` | 移至 `core/components/`。原 `minecraftui::media` 资源导出仍可用 |
| `minecraftui-skia`，`core/render/skia/` | [minecraftui-renderer](../core/renderer/Cargo.toml) 或 `minecraftui::renderer` | 新位置为 `core/renderer/`。从主包导入时开启 `skia` |
| `minecraftui-winit` | `minecraftui::platform::desktop` | 删除原包依赖，改用主包的 `platform` 特性 |
| `minecraftui-backend-android` | `minecraftui::android` | 同样使用 `platform`。`AndroidHost` 和按键、指针转换入口保留根导出 |
| `minecraftui-audio`、`minecraftui-i18n` | `core/audio/`、`core/i18n/` | 路径和包名不变 |

若要逐步替换旧导入，Cargo 可把新包临时映射为旧依赖名。例如下列配置允许旧的 `use minecraftui_core::Scene;` 继续编译。

```toml
[dependencies]
minecraftui-core = { package = "minecraftui-runtime", path = "../MinecraftUI/core/runtime" }
```

## 需要回归的行为

- `MinecraftTextField` 和 `MinecraftTextArea` 获得焦点时都只通过闪烁光标提示输入位置，边框保持原样。文字选区和输入法预编辑下划线保持不变。
- **滑块**。未指定初值时取最终范围的下界。小数步长先计算刻度，绑定整数信号时再取整。整数分段受可表示范围限制。依赖固定初值的调用请显式写 `default_value`。
- **两个编辑器**。普通 `Signal` 只共享值。数字框允许手动输入非刻度值，滑块按自己的刻度调节。绑定同一个 `IntField` 时，字段的范围和步长优先，声明顺序不改变结果。见[示例](guide.md#单独调整控件的规则)和[运行用例](../include/tests/shared_field.rs)。
- **桌面呈现**。Windows 的自动模式优先尝试 Vulkan 交换链。需要原先的缓冲区行为时用 `.with_presentation_mode(PresentationMode::Buffered)`。只有 `RenderMode::Cpu` 会直接跳过 Vulkan。详见[渲染设置](guide.md#选择渲染和提交方式)。
- **Android**。把 Ainqh 的 `core/platform/android/kotlin` 和 `core/platform/android/proguard-rust.pro` 分别改为 `include/src/platform/android/kotlin` 和 `include/src/platform/android/proguard-rust.pro`。同时更新复制到应用的宿主代码，核对动态库名和打包后的 JNI 导出。新版 `MinecraftActivity` 默认优先尝试 Vulkan 直呈。需要保留缓冲区路径时，覆盖 `useVulkanSwapchain()` 并返回 `false`，或显式指定 `PresentationMode::Buffered`。见[宿主接入](guide.md#android-宿主)。
- **直接管理交换链**。旧的 `AndroidSwapchain::open(window, size, &renderer)` 改为 `minecraftui::renderer::Swapchain::open_android(window, &renderer)`。尺寸在每次 `draw` 时传入。使用 `Application` 的应用不需要直接调用。
- **脚本**。Gallery 的 Android 和 iOS Cargo 清单从各自的 `bridge/` 上移一级，iOS 包改名为 `minecraftui-gallery-ios`，静态库名仍为 `libminecraftui_ios.a`。独立接入用例移至 [tools/consumer](../tools/consumer/)，性能采样用 `.\scripts\Check.ps1 -Offline -Profile`。

## Android Gallery 的检查器

Android Gallery 构建现已启用 `inspector`。使用顶栏放大镜打开[实时渲染诊断](guide.md#在手机上查看-gallery-渲染诊断)。框架本身的默认特性保持不变，已有应用无需更改初始化代码。自定义 Android 宿主可选实现 `AndroidApp::render_inspector` 并返回当前窗口的检查器，以接收实时数据。

## 验证自己的项目

先更新依赖并运行 `cargo check --all-targets` 和 `cargo test`。Android 还需走应用自己的 Ainqh 构建。框架仓库运行 `.\scripts\Check.ps1 -Offline` 会在单独的 Cargo 工作区验证无窗口应用、导航、检查器、文档代码和纯运行时。实际执行范围见[验证记录](VERIFICATION.md)。

## 更早的 0.4 源码

[迁移工具](../tools/migrate/)只识别 0.4 语法。1.1 项目无需运行它。处理旧项目时先在工作副本上检查报告，再对确认属于旧版的文件应用转换。混合版本的调用要逐项复查。

```powershell
cargo run --locked -p minecraftui-migrate -- --check --from-0.4 ../MyApp/src
cargo run --locked -p minecraftui-migrate -- --apply --from-0.4 --test-tags ../MyApp/src
```

自动转换后的业务身份、事件副作用和恢复键仍需通过实际页面检查。
