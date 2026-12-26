# MinecraftUI 1.1 构建与验证

[快速开始](../README.md#快速开始) · [迁移指南](MIGRATION.md) · [开发规范](../CONTRIBUTING.md) · [项目结构](PROJECT-TREE.txt)

## 1.1 验证范围

本次目标为 Windows x64 和 Android arm64-v8a。检查器默认关闭，本次自测版单独启用 `inspector`。接入与构建方式见[启用 Inspector](#启用-inspector)。Android 直呈为手动选用的实验路径，实际手机上的交互、旋转、前后台切换、图像一致性和性能由使用者验证。1.0 的真机与离屏记录仅用于参考。

### 构建和安装结果

| 目标 | 1.0 标准版 | 1.1 标准版 | 1.1 自测版 | 开启 Inspector 增量 |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 EXE | 36,879,872 B | 36,915,712 B | 37,045,760 B | 127 KiB |
| Android arm64-v8a APK | 37,885,553 B | 37,983,924 B | 38,078,132 B | 92 KiB |

两端均由 Ainqh 编译 Release。表中记录自测版交付时的实测字节数，随代码、工具链、签名和包对齐变化。工程内 13 个工作区包已更新至 `1.1.0`，锁文件的 250 个第三方条目均未变化。

- **Windows** 核对 PE 机器类型为 x64，产品版本为 1.1，文件版本为 1.1.0。工作区默认配置通过 218 项，全特性配置通过 222 项，两套测试有重合。两者常规运行时各跳过同一个驱动用例，另跑 Skia 专项 11 项全部通过，包含 Vulkan 与 CPU 的缩放、尺寸变化和窗口切换对照。
- **源码复建** 从 Git 已跟踪和未被忽略的新文件中复制源码，排除本机构建目录、配置与签名文件。使用本机工具链和依赖缓存，在独立目录中通过结构检查和 Windows x64、Android arm64-v8a 标准版构建。未将复建包安装到手机。
- **使用方与文档** 独立使用方、迁移和导航示例已运行。9 段文档示例中 8 段实际执行，1 段桌面窗口示例编译通过。默认与全特性 Clippy、格式和结构检查通过。离线手册验证 75 个 Gallery 页面、10 个组合示例和 66 个事件签名。
- **Android** APK 通过签名、16 KiB 对齐、元数据、许可文本与 27 个 JNI 导出检查。确认快捷方式资源包含两种启动动作。OnePlus PKX110 以原签名覆盖安装自测版，从 `1.0 (5)` 更新到 `1.1 (6)`。安装后核对包名 `dev.minecraftui.gallery`、版本、ABI 和 APK 的 SHA-256，手机上的安装包与自测包逐字节校验一致。此次没有启动手机应用，没有验证手机上的渲染或交互，没有使用模拟器。

## 复现检查

在仓库根目录用 PowerShell 运行 [Check.ps1](../scripts/Check.ps1)。无分项参数时执行核心与文档检查。`-Offline` 需要预先准备依赖。允许联网准备依赖时可省略。`-All` 不会安装应用、创建版本标签或发布。

```powershell
.\scripts\Check.ps1 -Offline -Doctor
.\scripts\Check.ps1 -Offline -Core
.\scripts\Check.ps1 -Offline -Docs
.\scripts\Check.ps1 -Offline -Gpu -Profile
.\scripts\Check.ps1 -Offline -Windows -Android
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings -D unreachable-pub -D clippy::redundant_clone
cargo test --locked --offline --workspace --all-features --no-fail-fast
```

| 参数 | 做什么 |
| --- | --- |
| `-Doctor` | 列出 Cargo、Rust、安装的目标、Node 和本地 Skia 二进制缓存 |
| `-Core` | rustfmt、全工作区所有目标的 Clippy 检查（含不可达公开声明和冗余克隆）、工作区测试、独立使用方、迁移编译运行和指南示例 |
| `-Docs` | 检查分层、文件名、相对链接和项目树，生成严格的 rustdoc、Markdown API 和离线可搜索站点 |
| `-WriteTree` | 显式更新 [文件树](PROJECT-TREE.txt)。新增或移动文件后运行。普通检查不会修改源码清单 |
| `-Gpu` | 启用 Skia 专项测试中需要 Vulkan 驱动的用例，强制 GPU 时失败会直接报告 |
| `-Profile` | 运行 Release 离屏对照，记录时间、工作量、进程工作集与缓存。与 `-Gpu` 同用时再跑一轮 Vulkan |
| `-Windows`、`-Android`、`-Emulator`、`-DeviceTests` | 分别通过 Ainqh 构建 Windows、ARM64、x86_64 模拟器、独立设备测试包。APK 另校验签名、16 KiB 对齐、元数据和 JNI 导出 |

## 工具链与材料

- Windows 需要支持 Rust 2024 的稳定工具链、rustfmt、Clippy、MSVC、Windows SDK、PowerShell 和 Node。工作区使用 [Cargo.lock](../Cargo.lock)。本轮 Node 为 `v24.24.0`，Rust 与 Cargo 为 `1.100.1`，Windows 目标为 `x86_64-pc-windows-msvc`。
- Android 使用 [ainqh.json](../ainqh.json) 和 [工具链适配脚本](../scripts/Invoke-Ainqh.ps1)。本轮 Ainqh 为 `0.6.0`，NDK 为 `29.0.14206865`，compile SDK 37、target SDK 35、min SDK 26。安装 Rust 目标 `aarch64-linux-android`，模拟器另需 `x86_64-linux-android`。准备 SDK Build Tools、JDK、Kotlin 编译器及标准库、D8、签名与对齐工具。
- 自动探测不适用时，可设置 `MINECRAFTUI_AINQH`、`MINECRAFTUI_VCVARS`、`MINECRAFTUI_RUSTUP_HOME`、`MINECRAFTUI_CARGO_HOME`、`MINECRAFTUI_ANDROID_SDK`、`MINECRAFTUI_ANDROID_NDK`、`MINECRAFTUI_JAVA_HOME`、`MINECRAFTUI_KOTLIN_HOME`。机器路径、证书和本地缓存不进入源码。
- 离线 Cargo 镜像可放在 `.ainqh/mirror-cargo`。`.ainqh/skia-cache` 使用 `{tag}/skia-binaries-{key}.tar.gz`。当前 `skia-safe 0.99.0` 构建启用 `textlayout`、内嵌 ICU、`pdf` 和 `vulkan`，需与所选目标匹配的预编译包。只有 PDF 的旧缓存无法满足当前特性。CPU 运行无需创建 Vulkan 设备，强制 Vulkan 要求可用的加载器与图形驱动。无窗口使用方可以禁用 `minecraftui` 的默认特性。

## Android 宿主接入

`minecraftui` 的 Git 依赖提供 Rust 控件、布局、渲染与 Android 桥接。应用还需要把 Kotlin 宿主与原生库打进同一个 APK。接入时可以沿用 [Gallery 的 Ainqh 配置](../ainqh.json)，按下列顺序核对。

1. **Rust 入口** 在应用的 [桥接包](../apps/gallery/android/bridge/Cargo.toml) 中声明 `cdylib`，依赖 [快速开始](../README.md#快速开始) 中的 `minecraftui`。将 `Application` 传给 `Activity::new`，再用 `minecraftui::android_main!` 注册创建函数。参见 [Gallery 入口](../apps/gallery/android/bridge/src/lib.rs)。
2. **Android 宿主** 从与 Rust 依赖相同的提交取用 [Kotlin 宿主](../core/platform/android/kotlin/)和[混淆规则](../core/platform/android/proguard-rust.pro)。让[应用 Activity](../apps/gallery/android/app/src/main/kotlin/MainActivity.kt) 继承 `MinecraftActivity`，传入的库名与 `[lib].name`、`modules.app.rust.library` 一致，省略 `lib` 前缀和 `.so` 后缀。
3. **打包** 在 `modules.app.source_sets.main` 配置 Kotlin 源目录、[清单](../apps/gallery/android/app/src/main/AndroidManifest.xml)、资源目录和[随包许可](../assets/licenses/)。按应用实际情况调整命名空间、入口与资源，保留框架的 JNI 包名。Gallery 通过 `.\scripts\Check.ps1 -Android` 构建 ARM64 APK。该脚本还会读取仓库的 `assets/fonts` 检查字体是否被重复打包。

## 启用 Inspector

- **自己的应用** 在 `minecraftui` 依赖中加入 `features = ["inspector"]`，参考 [Inspector 示例](../include/examples/inspector.rs) 给 `Application` 安装检查器，并为它提供打开入口。
- **桌面 Gallery** 在仓库根目录运行 `cargo run --locked -p minecraftui-gallery-desktop --features inspector`。
- **Ainqh 构建** 在 [ainqh.json](../ainqh.json) 中将目标的特性设置为 `["inspector"]`。Windows 对应 `rust.features`，Android 对应 `modules.app.rust.features`。执行相应构建命令，构建标准版时恢复为空数组。

点击 Gallery 顶栏放大镜进入只读模式。点选控件查看尺寸、父节点和事件目标，在“层级”中浏览节点树。按返回键或 Esc 退出。

## 真机检查 Vulkan

### 在 Gallery 中区分两种路径

1. 普通启动使用保留帧。长按 Gallery 应用图标选择“Vulkan 直呈”启动实验路径。“标准呈现”回到保留帧。选项只影响该次启动的窗口。
2. 在自测版进入组合控件，打开顶栏放大镜，选择“帧与渲染”，点击“刷新采样”。向下滚动查看最近一次提交。标准路径显示 `Vulkan · ANativeWindow` 或 `CPU · ANativeWindow`。前者在重绘时有 `Readback` 和 `Copy`，复用帧会省略部分阶段。
3. 直接呈现应看到 `Vulkan · Swapchain`，重复刷新时 `Swapchain frames` 增长。若看到 `Swapchain fallback`，后面是退回标准路径的原因。请比较同一尺寸和相同操作下的字体、边框、色彩和滚动，尤其留意横竖屏切换、切到后台再回来以及弹窗关闭后的画面。
4. 面板只统计已经完成的宿主阶段。读回可能包含 GPU 等待，呈现阶段可能只代表入队。面板自身有开销，采样毫秒数不能直接换算为实际屏幕帧率。判断最终收益需要关闭检查器后单独测量。

### 可选的 ADB 检查

先用 `.\scripts\Check.ps1 -Offline -Android` 构建 ARM64 版本，用 `adb devices -l` 确认手机序列号。解锁手机并授权 USB 调试后运行以下命令。`-Install` 通过 `adb install -r` 覆盖更新 Gallery，保留数据，不安装其他测试应用。已安装同版时可省略此开关。若签名不同，请先核对签名来源。

```powershell
$phone = "<手机序列号>"
.\scripts\Test-Android.ps1 -Serial $phone -Phone -Install
```

若桌面启动器不展示快捷方式，可使用下列命令重新启动直呈窗口。请先保存当前应用内的临时操作。

```powershell
adb -s $phone shell am start -S -n dev.minecraftui.gallery/.MainActivity -a dev.minecraftui.gallery.SWAPCHAIN
```

建议在操作前后各运行一次同一脚本并去掉 `-Install`。脚本从同包名的 Activity 中筛选 `mResumed=true` 的窗口。人工排查时也可以用下方命令读取各窗口的累计值。若返回多个窗口，以 Activity 标识区分，切勿把后台旧窗口与前台窗口的计数相减。

```powershell
adb -s $phone shell dumpsys activity dev.minecraftui.gallery/.MainActivity minecraftui-render
```

[Android 入口](../core/platform/android/kotlin/MinecraftActivity.kt) 在请求时读取 [宿主计数](../core/platform/android/src/host.rs)。观察同一进程同一个 Activity 的增量，切换进程或重新创建窗口后计数重新开始。

| 字段 | 如何判断 |
| --- | --- |
| `mode` | 窗口请求的策略。`Auto` 优先 GPU，`Gpu` 要求 GPU，`Cpu` 使用 CPU。仅看此字段不能断定实际路径。 |
| `presentation` | `buffer` 为保留帧经原生缓冲提交。`swapchain` 表示当前使用交换链。 |
| `swapchain` | 由 `vkQueuePresentKHR` 接受的帧数。核对当前呈现路径及连续采样中此计数的增量。 |
| `direct_issue` | 直接呈现降级时的具体原因。未请求直呈时也可为 `none`。 |
| `vulkan` | 成功提交的 Vulkan 绘制总数，包含离屏回读和交换链。仅凭此计数无法区分两者。 |
| `cpu` | CPU 光栅绘制并成功提交的帧数，包含自动回退。 |
| `reused` | 直接复制已有像素的提交次数，不计入 CPU 或 Vulkan。 |
| `issue` | 最近一次绘制的错误或回退阶段。`none` 表示该次无错误。 |
| `adapter` | 所选物理设备与驱动报告的 Vulkan API 版本。设备可用版本和程序实际请求的版本可不同。 |

### 1.0 真机记录

OnePlus PKX110，Android 16 / API 36，ARM64，1216 × 2640。原 Gallery 0.4.0 在保留数据的前提下覆盖到 1.0。Skia 选择 Adreno (TM) 830，驱动报告 Vulkan 1.3.284，代码使用 Vulkan 1.1 核心功能。

手机中安装的 APK 与本次 Ainqh 构建产物的 SHA-256 均为 `ad0590110a3c41a77727fff297d9b83cce22be87d6bef6d7f4d259f669b70625`。此值用于识别本次实测文件，重新构建或更换签名后可能变化。

| 同一窗口的读数 | Vulkan | CPU | 复用 | 最近错误或回退 |
| --- | ---: | ---: | ---: | --- |
| 冷启动后首次读取 | 40 | 0 | 0 | none |
| 往返滚动前 | 4,121 | 0 | 0 | none |
| 向上滚动后 | 4,232 | 0 | 1 | none |
| 返回后 | 4,364 | 0 | 2 | none |

往返观察期间新增 243 次 Vulkan 提交和 2 次复用。上述数值包含同一窗口同时发生的动画，不能据此计算屏幕帧率或断言 GPU 相比 CPU 提速。1.0 的 [Skia Vulkan 路径](../core/render/skia/src/vulkan.rs) 使用持久离屏目标，读回 RGBA 后再完整复制到 ANativeWindow。没有直接使用 Vulkan 交换链，CPU 仍会参与布局、指令准备与缓冲复制。

### 其他目标的可选检查

使用独立 x86_64 的 `dev.minecraftui.gallery.checks`，将示例序列号换成测试模拟器的实际序列号。检查包中的输入测试使用内存剪贴板和模拟文件返回，不读取个人文件。

```powershell
.\scripts\Check.ps1 -Offline -DeviceTests
.\scripts\Test-Android.ps1 -Serial emulator-5554 -Install
```

## 产物

| 输出 | 默认路径 | 范围 |
| --- | --- | --- |
| Windows | `.ainqh/work/rust/target/release/minecraftUI.exe` | x86_64 Release，`--version` 显示完整版本，`--licenses` 显示许可 |
| Android | `.ainqh/out/android/release/app/apk/app-release.apk` | `dev.minecraftui.gallery`，ARM64 |
| Android 模拟器 | `.ainqh/out/android/emulator/app/apk/app-emulator.apk` | 同一应用 ID，x86_64 |
| 设备检查 | `.ainqh/out/android/checks/app/apk/app-checks.apk` | `dev.minecraftui.gallery.checks`，x86_64，仅此源集含检查入口 |
| 文档 | `target/minecraftui-docs/index.html`、`target/minecraftui-docs/API.md` | 站点可本地打开，默认值与条件行为分别记录 |
| 类型参考 | `target/doc/minecraftui/index.html` | 由 rustdoc 生成 |

Android 当前为 `versionName 1.1`、`versionCode 6`，Cargo 为 `1.1.0`。Ainqh 的 release 仍使用调试签名。发布 APK 前请配置发行签名。勿用不同证书直接升级用户安装的版本。

## 1.1 新增回归

- [页面栈](../include/tests/navigation.rs) 检查重复进入、替换与重置、根页返回、多层弹窗、空白页、焦点、历史恢复和损坏输入。[Gallery](../apps/gallery/ui/tests/navigation_gallery.rs) 验证跨页面的非零滚动偏移、开关状态和旧版记录。
- [组合更新](../include/tests/composition.rs) 检查字段派生、动态依赖释放、等价输入跳过声明与固定兄弟项复用。100 行固定高度开关的离屏对照中，初帧后每步改变一行。相同输入可复用时，每次有 100 次比较、1 次行函数调用、2 次声明、4 次实际测量和 2 次重录。强制所有输入失效时相应为 100 次比较、100 次行调用、101 次声明、103 次测量、101 次重录。两条路径共 7 帧的绘制命令逐帧相同。这组计数只说明工作量变化。
- [依赖收集](../core/runtime/tests/paint_cache.rs) 检查内层计算中断后外层仍能继续订阅信号。
- [Inspector](../include/tests/inspector.rs) 检查点选、隔离、关闭、节点卸载，以及同一帧的采样与宿主绘制命令是否一致。Gallery 宽屏和窄屏用例检查同一原生开关及其整行事件目标。交换链的格式选择、数量上限与错误分类有[独立测试](../core/render/skia/src/vulkan/android.rs)，该检查不涉及手机驱动。

## 1.0 历史回归记录

- 1.0 工作区通过 207 项测试。要求 Vulkan 设备的 1 项在 Skia 专项测试中单独通过。8 段文档用例中 7 段实际运行，桌面窗口示例编译通过。API 生成核对 75 个 Gallery 页面、10 个组合用例和 66 个事件签名。
- API 37 模拟器的独立输入检查受系统桌面无响应弹窗影响，未完成本轮复验。本页 Android Vulkan 结论基于已覆盖安装的真机应用，不能外推到该套输入检查。
- Windows、Android ARM64 与 Android x86_64 均通过 Ainqh 构建。Android APK 已检查签名、16 KiB 对齐、版本、架构和原生方法导出。真机结论仅来自上述 ARM64 的实际应用窗口。
- CPU 与 Vulkan 是否有速度差异需要在同一台设备、同一场景下分别计时。下方的 Windows 数据不代表手机性能。
- Android 系统剪贴板、真实文件提供方、不同输入法、物理扬声器、低内存恢复和其他厂商的 GPU 未在本次真机检查中覆盖。完整无障碍专题与其他操作系统的实机验证未纳入本版结论。

下表把历史验收编号映射到源码及复现入口。列出检查项不代表它已经在每个目标平台运行。

| 项目 | 关注点与复现入口 |
| --- | --- |
| T01 基线 | 从 0.4.0 r2 的工作区升级。迁移前保存应用改动，区分版本号、业务键和快照版本 |
| T02 构造默认值 | [六项反例](src/defaults.json) 包含 NumberInput.editable、Dialog.show_close_button、Tooltip.show_on_hover、Tooltip.show_on_focus、Progress.animated、AppBar.divider，真实默认值均为 true，附单独的构造测试 |
| T03 离线工具链 | 工具链探测、本地 Cargo 与 Skia 缓存、Ainqh 的 Rust、Kotlin、资源源集和产物检查 |
| T04 分层和组合 | [独立使用方](../scripts/Test-Consumer.ps1) 编译最小应用、迁移后旧应用、无窗口宿主和只引用核心的元素，核对反向依赖 |
| T05 设置行迁出 | [Gallery 设置测试](../apps/gallery/ui/tests/settings.rs) 覆盖密度、外框、分隔和整行激活。[开关几何](../apps/gallery/ui/tests/switch_geometry.rs) 对照轨道、滑块、阴影与 I/O 标记 |
| T06 重声明 | 灵敏度从 100 改为 135，修改标题语言、密度、增删提示后仍为 135，新记录独立初始化 |
| T07 换行 | 480 → 240 → 480 时检查开关焦点、值、编辑会话、反向选区。见同一组 [设置测试](../apps/gallery/ui/tests/settings.rs) |
| T08 身份与卸载 | [组合测试](../include/tests/composition.rs)、[可见性](../include/tests/public_api.rs) 覆盖局部键、重复键诊断、重排、隐藏与折叠、订阅和资源回收 |
| T09 入口与来源 | [文字](../include/tests/typography.rs) 以 16 号字号对照两种入口的 1 → 2 → 1 缩放。[文本](../include/tests/editing.rs) 和 [开关](../include/tests/interactive_controls.rs) 验证拒绝、换绑与解绑，包含相同内容的不同信号 |
| T10 异步隔离 | [请求回传](../include/tests/application.rs) 与 [文件选择](../components/tests/file_input.rs) 验证到达前后撤销、卸载、换绑、关窗和多个有效返回 |
| T11 布局与命中 | [布局](../include/tests/modifier.rs) 覆盖逐边覆盖、尺寸与外边距、比例、换行、叠放、命中和变换后的语义边界 |
| T12 输入竞争 | [手势](../include/tests/gestures.rs) 覆盖鼠标与触摸仲裁、键盘、单击双击、长按连发互斥。实际触控手感需物理设备 |
| T13 自定义 Dialog | [表单会话](../include/tests/custom_dialog.rs) 验证新草稿、取消、校验、拒绝关闭、旧回调、重试与单次结果 |
| T14 浮层顺序 | [浮层](../include/tests/layers.rs) 与 Gallery 横屏测试检查短屏滚动、菜单、Esc、逐层关闭和焦点恢复 |
| T15 增量测量 | [预留宽反例](../core/runtime/tests/incremental.rs) 对照完整路径和增量路径。[绘制缓存](../core/runtime/tests/paint_cache.rs) 验证依赖切换 |
| T16 动效与计时 | [动画测试](../include/tests/motion.rs) 检查中途反向、禁用、隐藏和离屏调度，功能性手势计时独立 |
| T17 文字与编辑 | [Skia 排版](../core/render/skia/tests/paragraph.rs) 与编辑测试覆盖双向文本、字素、粘贴、撤销重做、预编辑、掩码和候选取消 |
| T18 语言与方向 | [消息](../include/tests/messages.rs) 验证局部覆盖、显式文案、回退、复数和方向，文字测试核对方向图标与普通图标 |
| T19 图片和图标 | [解码](../components/src/media/images.rs) 和 [资源注册](../include/tests/assets.rs) 覆盖请求合并、换源、物理密度、九宫格、命名空间、压力回收及重解码 |
| T20 长列表 | [虚拟化](../include/tests/lazy.rs) 覆盖 4000 → 4120 的头部插入、删除后回退、变高、横向滚动和离屏挂载范围 |
| T21 轻量恢复 | [快照](../include/tests/snapshot.rs) 验证显式键、记录隔离、未知版本、损坏条目、缺失锚点和有界离屏状态 |
| T22 平台输入 | [Android 检查](../apps/gallery/android/app/src/checks/kotlin/WindowChecks.kt) 使用真实 InputConnection 验证 UTF-16 与码点删除、提交和旧连接失效。剪贴板使用内存实现，文件选择使用请求与取消回传 |
| T23 Skia | [执行测试](../core/render/skia/tests/execution.rs)、[Android 原生缓冲检查](../apps/gallery/android/app/src/checks/kotlin/RenderChecks.kt) 和下方逐帧对照覆盖 CPU、Vulkan、尺寸变化和缓存回收 |
| T24 故障恢复 | [帧调度](../core/runtime/src/frame.rs)、[执行器](../core/render/skia/src/execution.rs) 以注入的设备丢失验证有限重试、自动回退和强制 GPU 错误。独立检查包包含暂停恢复与表面重建用例 |
| T25 音效 | [音效系统](../core/audio/src/) 验证共享解码、混音峰值限制、窗口隔离、过载、暂停清理与一次性消费。没有在物理扬声器上确认效果 |
| T26 性能 | 固定脚本对照时间、声明、测量、重录、重绘面积、缓存和进程工作集，详见下节 |
| T27 迁移 | [语法树迁移](../tools/migrate/src/main.rs) 保留业务值、路径、Unicode 和注释。测试歧义报告、只读不写入、独立工程改写后编译运行 |
| T28 文档和规范 | [源码文档检查](../tools/migrate/src/conventions.rs)、[结构检查](../scripts/Check-Structure.mjs)、[文档生成](../scripts/Generate-Api.mjs) 与指南 doctest 分别核对私有声明、公开文档、示例与行为 |
| T29 平台交付 | 按上述路径区分桌面、Android ARM64、模拟器与检查包。iOS 工程保留，未在 Apple 工具链上构建。未验证 Linux 和 macOS 平台运行 |

## 1.0 Windows 离屏性能记录

本次实测在 Windows 10.0.26300、Intel Core i7-1185G7、Iris Xe 驱动 32.0.101.7085 环境进行。[固定脚本](../apps/gallery/ui/examples/profile.rs) 使用 Release、880 × 660、缩放 1、框架默认字体和同机系统回退。每步推进 16 ms 逻辑时钟，每个场景预热 24 帧，再采样 120 帧。编辑循环输入并删除「界」，滚动每步 13 个逻辑单位，多层弹窗每 6 帧改变内层开关。

完整与增量路径均由 1.0 版本的同一份程序执行。计时包含输入推进、场景准备和离屏绘制，排除逐像素核对、统计与系统窗口合成。两个后端各自在自身路径内完整比较，正式样本合计 960 对。没有将 CPU 字体光栅化与 GPU 字体光栅化设为逐像素相同的要求。

| 场景 | CPU 完整 P50 / P95，ms | CPU 增量 P50 / P95，ms | Vulkan 完整 P50 / P95，ms | Vulkan 增量 P50 / P95，ms |
| --- | --- | --- | --- | --- |
| 静止 | 0.157 / 0.379 | 0.005 / 0.016 | 1.386 / 3.421 | 0.022 / 0.049 |
| 编辑 | 0.181 / 0.350 | 0.044 / 0.097 | 1.231 / 3.174 | 0.571 / 2.258 |
| 滚动 | 0.330 / 0.620 | 0.246 / 0.503 | 1.222 / 1.614 | 1.033 / 1.348 |
| 多层弹窗 | 2.017 / 3.477 | 0.029 / 2.305 | 1.588 / 4.692 | 0.050 / 2.197 |

| 场景 | 每帧重声明，完整 → 增量 | 每帧测量 | 每帧重录节点 | 增量重绘面积 | 增量路径的完整 / 局部 / 复用帧 |
| --- | --- | --- | --- | --- | --- |
| 静止 | 0 → 0 | 18 → 0 | 13 → 0 | 0% | 0 / 0 / 120 |
| 编辑 | 0 → 0 | 19 → 0 | 14 → 1 | 4.13% | 0 / 120 / 0 |
| 滚动 | 2 → 2 | 114 → 24.75 | 50 → 42 | 72.54% | 0 / 120 / 0 |
| 多层弹窗 | 2.17 → 2.17 | 45 → 5 | 29 → 4.42 | 16.67% | 20 / 0 / 100 |

每个 RGBA 缓冲占 2,323,200 字节。样本中解码缓存峰值 2,304 字节，渲染图片缓存峰值 4,608 字节，Vulkan 缓存最高 11,914,848 字节。PowerShell 每 50 ms 读取测试进程峰值工作集，CPU 轮观测到 27,418,624 字节，Vulkan 轮观测到 103,448,576 字节。每轮同时存在完整和增量两个场景，工作集包含运行库与驱动等开销，不能据此估算单个应用窗口的内存。

静止页可以直接复用已有像素。文本编辑只重录局部内容。滚动会影响较大区域，因此收益更有限。多层弹窗的低中位数包含 100 个复用帧，应同时看 P95。1.0 的 Vulkan 路径需要离屏读回，桌面端仅在目标缓冲可复用时局部提交，Android 仍完整提交原生缓冲。结果仅供同机复现和回归参考，未设跨设备性能承诺。
