# MinecraftUI

MinecraftUI 是一个用 Rust 声明界面、用 Skia 绘制的 Ore UI 风格控件库。控件的边框、立体线条和交互状态由代码绘制，图标和音效使用独立资源。Gallery 提供组件总览、图标总览和按类别组织的组件页面，可以查看交互状态、Rust DSL 和常用属性说明。界面文案支持简体中文、英文和跟随系统语言。

## 声明一个响应式界面

在 Rust 应用中将 `minecraftui` 的路径依赖指向本仓库的 `include` 目录。`Ui` 按声明顺序收集控件，挂载后的 `Scene` 由窗口宿主驱动。

```rust
use minecraftui::{Binding, OreUiSize, Scene, Signal, Ui};

fn scene() -> Scene {
    let saved = Signal::new(false);
    let status = saved.clone();
    let mut ui = Ui::new();

    ui.minecraft_text("status")
        .text(Binding::derive(move || {
            if status.get() { "已保存" } else { "待保存" }.to_owned()
        }));
    ui.minecraft_button("save")
        .text("保存")
        .size(OreUiSize::Medium)
        .on_activate(move |_| {
            saved.set(true);
        });

    ui.mount()
}
```

## 源码入口

| 路径 | 职责 |
| --- | --- |
| [include/](include/) | 公开的 Rust DSL、响应式数据和控件入口 |
| [components/](components/) | 控件的样式、行为、插槽和事件 |
| [core/runtime/](core/runtime/) | 组件树、布局、输入、生命周期和绘制命令 |
| [core/render/skia/](core/render/skia/) | Skia 绘制、文字度量和图标解码 |
| [core/i18n/](core/i18n/) | UI 文案目录、语言回退和格式化 |
| [apps/gallery/](apps/gallery/) | Gallery 展示代码和各平台宿主 |

Gallery 的翻译文件位于 [apps/gallery/ui/locales/](apps/gallery/ui/locales/)。

## 运行桌面 Gallery

安装支持 Rust 2024 的稳定版 Rust 工具链。在 Windows 上，还需要通过 Visual Studio Installer 安装「使用 C++ 的桌面开发」工作负载，包含 MSVC 和 Windows SDK。在仓库根目录运行以下命令。首次构建会获取 Cargo 依赖和对应平台的 Skia 库。

```powershell
cargo run --locked --release -p minecraftui-gallery-desktop
```

Windows 上生成的可执行文件位于 `target/release/minecraftUI.exe`。

## 平台

| 平台 | 源码入口 | 当前状态 |
| --- | --- | --- |
| Windows | [桌面 Gallery](apps/gallery/desktop/) | Release 构建已验证 |
| Android | [Kotlin 宿主与 Rust JNI 桥接](apps/gallery/android/) | ARM64 设备上已验证安装。公开仓库提供宿主和桥接源码，APK 需自行配置打包 |
| Linux | [winit 桌面入口](apps/gallery/desktop/) | 实机运行待验证 |
| iOS | [Xcode 工程与 Rust 桥接](apps/gallery/ios/) | iOS 目标构建及实机运行待验证 |

## 项目参考与致谢

- 感谢 **mcui-oreui** 项目提供 Ore UI 控件样式、状态、图标和 Gallery 展示的参考。来自该项目的图标许可随 [assets/icons/LICENSE](assets/icons/LICENSE) 保留。 [源代码](https://github.com/ShenYuanOR/mcui-oreui) · [组件文档](https://shenyuanor.github.io/mcui-oreui/)
- **CoreUI** 为早期 Ore UI 控件的外观和交互提供参考。 [源代码](https://github.com/Spectrollay-OreUI/CoreUI)
- **Freya** 为组件组合、基础元素分层和响应式更新提供架构参考。 [源代码](https://github.com/freya-rs/freya)
