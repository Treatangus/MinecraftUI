# MinecraftUI 1.1

用 Rust 组合 Minecraft Ore UI 风格的界面。应用声明界面和业务行为，框架负责状态、布局、绘制、输入、焦点、弹层和窗口调度。Gallery 提供简体中文、英文和跟随系统三种语言选项。

**1.1** 新增轻量页面栈、按字段订阅、可比较的组合输入和可选 Inspector。Gallery 使用这些导航能力展示原生控件与自定义 View。Windows 和 Android 默认由 Skia 自动选择 Vulkan 或 CPU。Android 另提供实验性 Vulkan 直接呈现。应用显示版本 `1.1`，Cargo 工作区统一为 `1.1.0`。

[升级对照与迁移](docs/MIGRATION.md) · [架构与依赖](docs/architecture.md) · [开发自定义 View](docs/component-architecture.md) · [完整文件树](docs/PROJECT-TREE.txt) · [验证记录](docs/VERIFICATION.md)

## 启动第一个窗口

在与 MinecraftUI 同级的 Rust 2024 项目中添加一个本地依赖。

```toml
[dependencies]
minecraftui = { path = "../MinecraftUI/include" }
```

将以下内容放入桌面应用的 `src/main.rs`。上下两个开关分别持有自己的值，点击任意一个都能更新对应的文案。

```rust,no_run
use minecraftui::prelude::*;

fn settings(ui: &mut Ui) {
    for (id, title) in [("friends", "好友上线"), ("downloads", "下载完成")] {
        ui.key(id, |ui| {
            let enabled = ui.state(true);
            ui.switch().text(title).bind_checked(&enabled);
            ui.view(move |ui| {
                ui.text(if enabled.get() { "已开启" } else { "已关闭" });
            });
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new(settings).run("MinecraftUI")
}
```

示例用稳定的业务 ID 做键，切换语言或重命名后仍能找到对应的状态。只需给出开关初值时，`ui.switch().text("音乐").default_checked(true)` 即可。需要跨窗口重建恢复时，使用 `ui.saveable("audio/music", true)` 并由宿主保存窗口快照。

## 页面与检查工具

- 用 `ui.navigation(起始页, 页面函数)` 声明路由，调用 `nav.push(page)` 进入详情。Esc 和 Android 返回会在弹层处理完成后返回上一页。标题栏和页面共用导航时使用 `ui.navigation_with(&nav, ...)`。见[可运行的导航示例](include/examples/navigation.rs)。
- 每次访问都有独立的 `ui.saveable` 和 `ui.saveable_scroll`。普通 `ui.state` 在离开页面后释放。持久化路由由应用选择，见[升级对照](docs/MIGRATION.md)。
- 开发构建启用 `inspector` 特性，按[检查器示例](include/examples/inspector.rs)安装。Gallery 顶栏的放大镜进入只读检查，点选可以看到实际尺寸、父节点和事件目标。切换“层级”浏览树，切换“帧与渲染”后点击“刷新采样”。返回或 Esc 退出。标准构建省略检查入口。

## 从 Gallery 查看真实代码

安装支持 Rust 2024 的稳定工具链。在 Windows 上还需要 MSVC 与 Windows SDK。首次构建需要可用的 Cargo 依赖和匹配目标平台、特性的 Skia 二进制包。

```powershell
cargo run --locked --release -p minecraftui-gallery-desktop
```

在 Windows 文件属性中可查看产品版本和文件版本。桌面程序支持 `--version` 与 `--licenses`。

打开左侧 **组合控件**，在同一处操作预览、查看调用代码和查看 View 实现。小屏可用左右箭头或下拉框换例子。点击控件名会进入原生控件页，返回后仍能接着查看当前示例。

| 想实现的交互 | 可直接阅读的代码 |
| --- | --- |
| 点击整行切换，点问号只展开说明 | [通知行实现](apps/gallery/ui/src/views/notification.rs) 和 [父级事件处理](apps/gallery/ui/src/showcase/combinations/notifications.rs) |
| 拖动滑块时数字框同步更新 | [共用一个值的输入控件](apps/gallery/ui/src/views/sensitivity.rs) |
| 在弹窗中自由排版，取消时丢弃草稿 | [自定义音量弹窗](apps/gallery/ui/src/dialogs/audio.rs) 和 [可内联的表单](apps/gallery/ui/src/views/audio.rs) |
| 复用框架控件、自定义宿主或自行绘制 | [最小设置行](apps/gallery/ui/examples/quickstart.rs)、[无窗口宿主](include/examples/custom_host.rs)、[核心元素](core/runtime/examples/element.rs) |

## 检查、文档和打包

在仓库根目录运行。`-Offline` 适用于已准备好缓存的机器，首次联网准备时可省略。Android 使用项目的 [Ainqh 配置](ainqh.json) 和 [工具链脚本](scripts/Invoke-Ainqh.ps1)。

```powershell
.\scripts\Check.ps1 -Offline -Core
.\scripts\Check.ps1 -Offline -Docs
.\scripts\Check.ps1 -Offline -Windows
.\scripts\Check.ps1 -Offline -Android
```

[Ainqh 配置](ainqh.json)中 `rust.features` 控制桌面特性，`modules.app.rust.features` 控制 Android 特性。把所需目标的空数组改为 `["inspector"]` 再执行同一条构建命令即可生成检查版。交付标准版时恢复为空数组。仅在本地查看桌面检查版也可运行 `cargo run --locked -p minecraftui-gallery-desktop --features inspector`。

`-Docs` 在 `target/minecraftui-docs/` 生成可离线搜索的 `index.html` 和 `API.md`，完整 Rust 类型文档在 `target/doc/minecraftui/index.html`。示例直接取自会被编译的 Rust 文件，默认值来自实际构造和行为测试。生成文件不提交到仓库。

### 在 Android 真机确认 Vulkan

普通启动使用保留帧。支持桌面快捷方式的 Android 启动器可以长按 Gallery 图标，选择“Vulkan 直呈”单独试用交换链，或用“标准呈现”切回。直接呈现采用全帧绘制，初始化失败或恢复失败后退回原生缓冲路径。

启用 Inspector 时，点击顶栏放大镜，选择“帧与渲染”并点击“刷新采样”。若最近提交显示 `Vulkan · Swapchain`，且多次刷新时 `Swapchain frames` 计数持续增长，说明当前窗口正在使用交换链。看到 `Vulkan · ANativeWindow` 表示使用标准 Vulkan 回读路径。

先用上面的 `-Android` 选项通过 Ainqh 构建，再从 `adb devices -l` 复制目标手机序列号。下列命令会用 ARM64 Gallery 覆盖安装并启动检查。已有同版 Gallery 时去掉 `-Install`。签名不一致时请保留原应用并检查签名来源。

```powershell
.\scripts\Test-Android.ps1 -Serial "<手机序列号>" -Phone -Install
```

同一活动窗口内 `vulkan` 增长表明 Vulkan 绘制成功提交。确认直接呈现还需看到 `presentation=swapchain` 和增长的 `swapchain` 计数。具体命令、回退原因与验证范围见[构建与验证](docs/VERIFICATION.md)。仓库默认采用调试签名。

参与开发请阅读 [贡献与代码规范](CONTRIBUTING.md)。设计决议和长期维护边界见 [架构文档](docs/architecture.md)。

## 项目参考与致谢

项目采用 [MIT 许可证](LICENSE.txt)。字体与图标的随附许可见 [字体许可](assets/licenses/OFL.txt) 和 [图标许可](assets/licenses/mcui-icons-MIT.txt)。

- 感谢 **mcui-oreui** 项目提供 Ore UI 控件样式、状态、图标和 Gallery 展示的参考。来自该项目的图标许可随 [assets/licenses/mcui-icons-MIT.txt](assets/licenses/mcui-icons-MIT.txt) 保留。 [源代码](https://github.com/ShenYuanOR/mcui-oreui) · [组件文档](https://shenyuanor.github.io/mcui-oreui/)
- **CoreUI** 为早期 Ore UI 控件的外观和交互提供参考。 [源代码](https://github.com/Spectrollay-OreUI/CoreUI)
- **Freya** 为组件组合、基础元素分层和响应式更新提供架构参考。 [源代码](https://github.com/freya-rs/freya)
