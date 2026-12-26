# MinecraftUI 1.1

MinecraftUI 是一套轻量的 Rust 跨平台 UI 框架，内置 Minecraft Ore UI 风格的控件、主题与交互反馈。开发者用普通 Rust 函数组合界面，框架负责状态更新、布局、输入和绘制。桌面与 Android 应用可以共用页面、组件和业务逻辑。

[框架能力](#框架能力) · [控件目录](#控件目录) · [平台支持](#平台支持) · [快速开始](#快速开始) · [文档与工具](#文档与工具)

## 框架能力

### 界面与组件

- **声明式组合**　自定义 View 可以是接收 `&mut Ui` 的函数。函数内部组合原生控件，通过参数和回调与外部交换数据。同一份表单可以放在页面或自定义 Dialog 中。
- **布局与滚动**　支持行、列、叠层、换行、栅格和共享边框。横向与纵向虚拟列表按可见范围加载，借助稳定的业务键在列表重排后保持滚动位置。
- **主题与资源**　统一管理颜色、字体、控件密度、动效和音效。支持图标、图片解码与缓存、语言切换、复数规则和从右向左布局。
- **自定义绘制**　需要独立实例时可实现 `Component`。通过 `Element` 和 `ElementExt` 可以自定义测量、绘制、命中区域与交互语义。

### 状态与交互

- **响应式状态**　`Signal` 和 `Binding` 支持单向读取、双向绑定和按字段订阅。`ui.view` 支持局部刷新，`ui.view_with` 可以复用输入未变的子视图。
- **生命周期**　组件可保存局部状态、共享上下文，并在挂载和卸载时管理订阅与异步回调。应用可选择需要写入快照的状态。
- **页面与浮层**　`Navigator` 支持入栈、返回、替换与重置。每次访问可分别保存页面状态和滚动位置。框架统一处理浮层关闭、返回顺序和焦点恢复。
- **输入与无障碍**　支持鼠标、触摸、手写笔、键盘、输入法预编辑、文本选区与剪贴板。控件可以声明可访问名称、角色、选中状态和操作目标。

### 渲染与调试

- **Skia 渲染**　支持 CPU 和 Vulkan。自动模式可在 GPU 路径不可用时回退到 CPU。框架按依赖更新布局，缓存绘制命令，并在条件允许时只重绘变化区域。
- **Inspector**　可选的应用内检查器，支持点选节点、浏览层级、检查实际尺寸与事件目标，以及查看帧统计和渲染路径。默认关闭。

## 控件目录

[Gallery](apps/gallery/ui/) 按 9 类组织 75 个展示页面，另有 [10 个组合示例](apps/gallery/ui/src/showcase/combinations/)。点击分类可查看对应的 Rust 用法。

| 分类 | 主要内容 |
| --- | --- |
| [基础控件](apps/gallery/ui/src/examples/basic.rs) | 按钮、图标按钮、开关、滑块、图标与图标框、分隔线、文本、格式化文本、链接 |
| [卡片组件](apps/gallery/ui/src/examples/cards.rs) | 卡片、内容项、标题、副标题、正文、操作区 |
| [表单与输入](apps/gallery/ui/src/examples/forms.rs) | 表单校验、文本框、多行编辑、数字输入、单选、复选、下拉选择、自动补全、文件选择 |
| [导航](apps/gallery/ui/src/examples/navigation.rs) | 标签页、侧栏、列表、面包屑、分页、折叠面板、步骤条 |
| [布局与滚动](apps/gallery/ui/src/examples/layout.rs) | 应用布局、顶栏、抽屉、容器、栅格、分区、面板、滚动视图、虚拟滚动 |
| [数据展示](apps/gallery/ui/src/examples/data.rs) | 表格、可排序数据表、头像、图片、徽标、标签、皮肤预览 |
| [浮层与对话框](apps/gallery/ui/src/examples/overlays.rs) | 遮罩、[自定义对话框](docs/component-architecture.md#自定义-dialog-内部布局)、确认框、菜单、工具提示 |
| [状态反馈](apps/gallery/ui/src/examples/feedback.rs) | 提示条、短消息、通知队列、进度条、加载动画、骨架屏、加载遮罩 |
| [界面配置](apps/gallery/ui/src/examples/configuration.rs) | Ore UI 主题、语言环境 |

## 平台支持

| 目标 | 接入方式与验证范围 |
| --- | --- |
| Windows x64 | 通过 `Application::run` 启动桌面窗口。已完成 1.1 构建与 CPU、Vulkan 渲染对照测试。 |
| Android ARM64 | 通过 [Ainqh](ainqh.json) 打包 Rust 与 Kotlin 宿主，已验证 APK 构建。默认使用原生缓冲，Vulkan Swapchain 直接呈现为可选实验功能。 |
| Linux、macOS | 提供基于 [winit 的桌面入口](core/window/winit/)，1.1 尚未在这两个系统上验证。 |
| iOS | 提供 [Xcode 工程和 UIKit 桥接](apps/gallery/ios/)，1.1 尚未验证 iOS 构建与运行。 |
| 自定义宿主 | 可关闭默认平台特性，由应用提供输入、时钟和呈现，直接获取框架生成的绘制命令。 |

## 快速开始

使用支持 Rust 2024 的稳定工具链。在应用的 `Cargo.toml` 中加入以下配置，即可通过 Git 引入 [MinecraftUI 1.1.0](https://github.com/Treatangus/MinecraftUI/commit/4d5e290b9f603c9baddde586e02061ab8eafb228)。

```toml
[dependencies.minecraftui]
git = "https://github.com/Treatangus/MinecraftUI.git"
rev = "4d5e290b9f603c9baddde586e02061ab8eafb228"
```

- **跟踪开发分支**　将 `rev` 一行换成 `branch = "master"`。使用 `cargo update -p minecraftui` 更新锁定的提交。
- **本地联调**　将 `git` 和 `rev` 两行换成 `path = "../MinecraftUI/include"`，路径指向框架的[公开入口](include/Cargo.toml)。
- **选择特性**　添加 `features = ["inspector"]` 启用检查器支持。使用[无窗口宿主](include/examples/custom_host.rs)时可设置 `default-features = false`。

桌面应用可从[创建窗口](docs/component-architecture.md#创建桌面窗口)开始。Android 应用通过 Git 引入 Rust 包后，还需[接入 Kotlin 宿主和资源](docs/VERIFICATION.md#android-宿主接入)。

## 文档与工具

在仓库根目录运行 `cargo run --locked --release -p minecraftui-gallery-desktop` 启动 Gallery。打开“组合控件”可以对照实际交互、调用代码和 View 实现。

| 主题 | 入口 |
| --- | --- |
| 控件组合与扩展 | [自定义 View 与 Dialog](docs/component-architecture.md) · [业务组件](apps/gallery/ui/src/views/) · [底层元素](core/runtime/examples/element.rs) |
| 页面与调试 | [导航栈](include/examples/navigation.rs) · [Inspector](include/examples/inspector.rs) · [真机验证 Vulkan](docs/VERIFICATION.md#真机检查-vulkan) |
| 项目接入与升级 | [构建与验证](docs/VERIFICATION.md) · [API 迁移指南](docs/MIGRATION.md) · [迁移工具](tools/migrate/) |
| 框架开发 | [架构设计](docs/architecture.md) · [完整目录](docs/PROJECT-TREE.txt) · [贡献规范](CONTRIBUTING.md) |

在 PowerShell 中运行 `.\scripts\Check.ps1 -Docs` 生成离线 API 手册，打开 `target/minecraftui-docs/index.html` 即可检索控件、属性、事件和示例。

## 许可与致谢

项目采用 [MIT 许可证](LICENSE.txt)。另见[字体许可](assets/licenses/OFL.txt)和[图标许可](assets/licenses/mcui-icons-MIT.txt)。

感谢 [mcui-oreui](https://github.com/ShenYuanOR/mcui-oreui) 提供控件样式、图标与 [Gallery 展示参考](https://shenyuanor.github.io/mcui-oreui/)，[CoreUI](https://github.com/Spectrollay-OreUI/CoreUI) 提供早期控件的视觉与交互参考，[Freya](https://github.com/freya-rs/freya) 提供组件组合与响应式更新的架构参考。
