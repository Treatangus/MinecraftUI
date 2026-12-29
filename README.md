# MinecraftUI 1.2

MinecraftUI 是一套用 Rust 编写的跨平台 UI 框架，默认采用 Minecraft Ore UI 风格。页面由普通 Rust 函数组合。桌面和 Android 可以共用布局、输入逻辑和状态，宿主负责窗口与呈现。

[快速接入](#快速开始) · [控件与资源](docs/guide.md) · [项目结构](docs/architecture.md) · [从 1.1 迁移](docs/MIGRATION.md) · [验证记录](docs/VERIFICATION.md)

## 快速开始

使用支持 Rust 2024 的稳定工具链。假设应用与本仓库位于同一父目录，在应用的 `Cargo.toml` 中添加依赖。主包依旧在 [include](include/Cargo.toml)。

```toml
[dependencies]
minecraftui = { path = "../MinecraftUI/include" }
```

把下面的内容保存到桌面项目的 `src/main.rs` 后运行 `cargo run`。首次构建需要 Cargo 依赖和对应平台的 Skia 二进制文件。Windows 构建还需要 MSVC 和 Windows SDK。

```rust,no_run
use minecraftui::prelude::*;

/** 保存一个可恢复的设置，并将它绑定到开关。 */
fn settings(ui: &mut Ui) {
    let enabled = ui.saveable("messages/friends", true);
    ui.column().padding(16.).gap(8.).content(|ui| {
        ui.text("通知设置");
        ui.switch().text("好友上线").bind_checked(&enabled);
    });
}

/** 由框架创建桌面窗口并处理输入。 */
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new(settings).run("MinecraftUI")
}
```

`saveable` 把值登记到窗口快照。跨进程恢复还需要宿主保存 `app.snapshot().as_json()`，下次启动用 `UiSnapshot::from_json` 和 `Application::restore` 读取。普通临时状态可直接使用 `ui.state`。

## 按需接入

| 使用方式 | 配置与入口 |
| --- | --- |
| 桌面或 Android 应用 | 默认开启 `platform`，包含 Skia。参考 [桌面入口](apps/gallery/desktop/src/main.rs) 与 [Android 接入](docs/guide.md#android-宿主) |
| 自己管理窗口和帧缓冲 | `default-features = false`，按需启用 `skia`。参考[无窗口宿主](tools/consumer/custom_host.rs) |
| 本地调试 | 开启 `inspector` 并用 [with_inspector](tools/consumer/inspector.rs) 安装检查器。默认关闭 |
| iOS Gallery | [Xcode 工程](apps/gallery/ios/) 通过静态库接入。平台实测范围见[验证记录](docs/VERIFICATION.md) |

布局支持行列、堆叠、滚动和虚拟列表。控件涵盖按钮、表单、导航、媒体、数据展示和浮层。可以从[设置行](tools/consumer/quickstart.rs)、[页面导航](tools/consumer/navigation.rs)和[自绘元素](tools/consumer/element.rs)开始。

## 运行 Gallery 和查阅 API

在仓库根目录运行 `cargo run --locked --release -p minecraftui-gallery-desktop`。Gallery 展示实际交互、调用代码和[业务组合](apps/gallery/ui/src/views/)。Android 通过项目 Ainqh 构建。Android Gallery 已启用[渲染诊断](docs/guide.md#在手机上查看-gallery-渲染诊断)，点击顶栏放大镜，选择“帧与渲染”即可查看实时读数。

运行 `.\scripts\Check.ps1 -Docs` 生成双语离线手册，打开 `target/minecraftui-docs/index.html` 检索控件、属性、事件和用法。已有离线缓存时加 `-Offline`。改动框架前请读[贡献规范](CONTRIBUTING.md)和[完整文件树](docs/PROJECT-TREE.txt)。

## 许可与致谢

项目采用 [MIT 许可证](LICENSE.txt)。另见[字体许可](assets/licenses/OFL.txt)和[图标许可](assets/licenses/mcui-icons-MIT.txt)。

感谢 [mcui-oreui](https://github.com/ShenYuanOR/mcui-oreui) 提供控件样式、图标与 [Gallery 展示参考](https://shenyuanor.github.io/mcui-oreui/)，[CoreUI](https://github.com/Spectrollay-OreUI/CoreUI) 提供早期控件的视觉与交互参考，[Freya](https://github.com/freya-rs/freya) 提供组件组合与响应式更新的架构参考。
