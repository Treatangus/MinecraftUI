# MinecraftUI

MinecraftUI 是一个用 Rust 声明界面、用 Skia 绘制的 Ore UI 风格控件库。控件的边框、立体线条和交互状态由代码绘制，图标和音效使用独立资源。Gallery 提供组件总览、图标总览和按类别组织的组件页面，可以查看交互状态、Rust DSL 和常用属性说明。界面文案支持简体中文、英文和跟随系统语言。

[快速接入](#快速接入) · [响应式界面](#声明一个响应式界面) · [布局与通用属性](#布局与通用属性) · [控件 API](#控件-api) · [运行 Gallery](#运行桌面-gallery) · [平台支持](#平台)

## 快速接入

本页对应 **MinecraftUI v0.3.0**。本版支持相邻控件共用边框、侧栏按内容调整宽度、滚动条覆盖显示、列表自定义正文和底部区域，以及对话框内的多级导航。皮肤查看器新增透明背景开关。[下载 Windows x64 和 Android ARM64 展示应用](https://github.com/Treatangus/MinecraftUI/releases/tag/v0.3.0)

把 MinecraftUI 与应用放在同级目录，应用的 `Cargo.toml` 可以直接引用本地源码。`minecraftui` 提供控件和场景，`minecraftui-winit` 提供桌面窗口、事件循环、Skia 渲染与音效。

```toml
[dependencies]
minecraftui = { path = "../MinecraftUI/include" }
minecraftui-winit = { path = "../MinecraftUI/core/window/winit" }
```

从 GitHub 引用源码时，让两个依赖使用同一版本标签，并提交应用的 `Cargo.lock` 固定修订版本。

```toml
[dependencies]
minecraftui = { git = "https://github.com/Treatangus/MinecraftUI.git", tag = "v0.3.0" }
minecraftui-winit = { git = "https://github.com/Treatangus/MinecraftUI.git", tag = "v0.3.0" }
```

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

`Ui` 的方法会立即将声明加入父节点，`mount()` 将整个树交给场景。每个同级节点需要唯一且稳定的 ID。`Signal::get()` 会登记读取依赖，`peek()` 只读当前值，`set()` 在值改变时通知订阅者。`Binding::derive` 用于派生只读属性，`bind_checked`、`bind_text` 和 `bind_value` 等接口让控件直接写入应用持有的信号。

| 常见事件 | 回调数据 | 使用场景 |
| --- | --- | --- |
| 按钮 `on_activate` | `InputSource::Pointer` 或 `InputSource::Keyboard` | 区分触摸、鼠标与键盘触发 |
| 开关 `on_change`、滑块 `on_commit` | `ValueChange<T>` 的 `old_value`、`new_value` 和 `source` | 已有值发生变更后保存设置 |
| 列表、侧栏 `on_change` | `MinecraftListEvent` 的 `value`、`selection` 和 `source` | 处理当前条目及选择集合 |

点击行内插槽中的独立控件会由子控件处理。`MinecraftListItem::new` 的第一个参数是选择值，同一列表或侧栏内要保持唯一。禁用行会阻止其子控件接收输入。

默认启用 `skia` 特性，`ui.mount()` 自动注入实际字体度量。编辑框的光标、点击定位和折行使用同一套字形进距。使用自定义渲染器的应用可以关闭默认特性，并通过 `ui.mount_with_context(metrics)` 注入 `Rc<TextMetrics>`。自定义组件通过 `cx.font_size(17.0)` 获取应用字号，通过 `cx.available_width()` 订阅扣除内边距和滚动槽后的容器宽度。

### 启动桌面窗口

把以上 `scene()` 与下面的宿主代码放入应用的 `src/main.rs`，执行 `cargo run`。宿主把输入和时钟转发给场景。`FrameObserver` 记录绘制期间读取的信号，让绑定更新能唤醒窗口。

```rust
use std::rc::Rc;
use minecraftui::{Bounds, Command, FrameObserver, Key, Pointer, Sound};
use minecraftui_winit::DesktopApp;

struct App {
    scene: Scene,
    frame: FrameObserver,
}

impl DesktopApp for App {
    fn layout(&mut self, width: f32, height: f32) {
        self.scene.layout(Bounds { width, height, ..Bounds::default() });
    }

    fn commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        self.frame.track(|| self.scene.paint(&mut commands));
        commands
    }

    fn set_frame_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        self.scene.set_frame_waker(waker.clone());
        self.frame.set_waker(waker);
    }

    fn pointer(&mut self, event: Pointer) -> bool { self.scene.pointer(event) }
    fn key(&mut self, event: Key) -> bool { self.scene.key(event) }
    fn accepts_text(&self) -> bool { self.scene.accepts_text() }
    fn input_text(&mut self, text: &str) -> bool { self.scene.input_text(text) }
    fn tick(&mut self, ms: u64) -> bool { self.scene.tick(ms) }
    fn set_time(&mut self, ms: u64) { self.scene.set_time(ms); }
    fn frame_delay(&self) -> Option<u64> { self.scene.frame_delay() }
    fn take_sound(&mut self) -> Option<Sound> { self.scene.take_sound() }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = App { scene: scene(), frame: FrameObserver::default() };
    minecraftui_winit::run("MinecraftUI", app)
}
```

### 接入 Android

在应用自己的 Rust `cdylib` 中引用 `minecraftui` 和 `minecraftui-backend-android`。为持有 `Scene` 的应用实现 `AndroidApp`，将它传给 `AndroidHost::new(app)`。`configure` 接收字号和安全区，`resize` 处理尺寸变化，`render` 根据实际 Surface 缓冲区调用应用的绘制回调，`trim` 在内存紧张时释放可重建缓存。Kotlin 负责生命周期、输入法和帧调度。让 `System.loadLibrary` 的名称与应用生成的 `.so` 对应。Gallery 的 `.so` 固定创建展示应用，外部项目使用自己的 JNI 入口。[AndroidHost](core/platform/android/src/host.rs) · [Kotlin 宿主](apps/gallery/android/app/src/main/kotlin/) · [JNI 会话](apps/gallery/android/bridge/src/jni.rs)

## 布局与通用属性

坐标、字号、尺寸和间距都使用逻辑像素。`ui.column` 从上到下排列，`ui.row` 先为固定宽度的元素分配空间，再让其余元素均分。需要按断点换行和调整顺序时使用十二列栅格 `minecraft_row` 与 `MinecraftCol`。

| 方法 | 接受的值 | 布局行为 |
| --- | --- | --- |
| `size` | `(宽, 高)`、`OreUiSize`、`MinecraftAvatarSize` | 同时声明两个轴，元组可混用像素和 `Length` |
| `width`、`height` | `f32` 或 `Length` | 默认宽度跟随容器，高度由内容决定 |
| `min_size`、`max_size` | 两个 `f32` | 约束两个轴的尺寸，实际空间受父级限制 |
| `min_width`、`max_width` | `f32` | 单独限制宽度，可与 `width(Length::Auto)` 搭配 |
| `min_height`、`max_height` | `f32` | 单独限制高度，短侧栏可按内容收缩，超过上限时滚动 |
| `aspect_ratio` | 正数 `f32` | 按宽高比计算自然高度，显式高度优先 |
| `flex_grow`、`flex_shrink` | 非负 `f32` | 横向分配额外宽度或缩减比例，0 表示优先保留原尺寸 |
| `wrap` | `bool` | `ui.row` 中按首选宽度和最小宽度换行，默认关闭。`MinecraftText` 中控制文字折行 |
| `accessibility_label` | `impl Into<Binding<String>>` | 提供当前节点的可访问名称，适合纯图标按钮 |
| `margin`、`padding` | `f32` 或 `Insets::new(左, 上, 右, 下)` | 外边距在命中区域外，内边距为内容留白 |
| `border_collapse` | `BorderCollapse::Auto`、`Separate`、`Collapse` | 设置标准外框的合并方式，默认 `Auto` |
| `border_edges` | `BorderEdges` | 限定可以绘制的外框边，例如 `BorderEdges::LEFT \| BorderEdges::RIGHT` |
| `gap` | `f32` | 行或列相邻子节点间的最小距离，默认 0 |
| `justify` | `MainAxisAlignment` | `Start`、`Center`、`End`、`SpaceBetween`、`SpaceAround`、`SpaceEvenly` |
| `align` | `CrossAxisAlignment` | `Start`、`Center`、`End`、`Stretch` |

`Length::Px(48.0)` 等价于 `48.0`。`Auto` 使用固有尺寸，文字可以按字形宽度测量。`Fill` 在有限空间内分配剩余尺寸。`Percent(35.0)` 表示可用空间的 35%，数值限制在 0 至 100。滚动内容沿纵轴按自然高度布局，独立的滚动区需要有界高度。`OreUiSize` 的 `ExtraSmall`、`Small`、`Medium`、`Large` 分别对应 100 × 28、130 × 34、200 × 40、272 × 48。

水平行先扣除间距和外边距，再分配百分比宽度。宽 300、间距 12 的两个 50% 子项各占 144。`minecraft_row` 默认基于实际容器宽度选取栅格断点，适用于嵌套面板和对话框。

### 共用边框

对话框、侧栏、布局停靠区、面板和静态卡片默认使用 `Auto`。同色不透明外框紧贴时，父容器保留外框，相邻区域共用一条宽 2 逻辑像素的分隔线。框线长度不同时，只有被完整覆盖的短边会合并。合并会释放重复框线的默认占位，显式设置的内容内边距仍然生效。

```rust
use minecraftui::{BorderCollapse, BorderEdges, Ui};

fn settings(ui: &mut Ui) {
    ui.column("sections").gap(0.0).content(|ui| {
        ui.minecraft_panel("world").title("世界");
        ui.minecraft_panel("display").title("显示");
    });
    ui.minecraft_sidebar("navigation")
        .border_collapse(BorderCollapse::Separate)
        .border_edges(BorderEdges::RIGHT);

    // 只保留上、下、左三条边。
    ui.minecraft_panel("details")
        .border_collapse(BorderCollapse::Separate)
        .border_edges(BorderEdges::ALL.without(BorderEdges::RIGHT))
        .title("详情");
}
```

`without()` 从当前组合中移除指定的边。例如 `BorderEdges::ALL.without(BorderEdges::TOP | BorderEdges::RIGHT)` 只保留左边和下边。

`Separate` 保留独立轮廓。需要让可点击卡片、立体列表项或带框滚动视图参与时，在相应控件或包裹它们的行、列上设置 `Collapse`。实际存在间隙、颜色不同、跨浮层或跨滚动视口的边线各自绘制。`border_edges` 只筛选控件已有的外框，可用 `|` 组合方向。矩阵高光、阴影和按钮选中条由各控件绘制。

### 自适应排列与图标

```rust
ui.row("actions").wrap(true).gap(12.0).content(|ui| {
    ui.minecraft_button("save")
        .min_size(120.0, 40.0)
        .flex_grow(2.0)
        .icon("save")
        .icon_size(28.0)
        .text("保存");
    ui.minecraft_button("cancel")
        .min_size(120.0, 40.0)
        .flex_grow(1.0)
        .text("取消");
});
```

带图标的控件默认使用 `24` 逻辑像素的正方形图标。`.icon_size(32.0)` 设置首选边长，实际图标受可用区域约束。列表、侧栏、选项卡、选择器和菜单可以在条目上单独覆盖父组件的值。`MinecraftSelectOption` 请通过 `new(value, title)` 构造，再调用 `.icon(...)` 和 `.icon_size(...)`。`MinecraftSelectPresentation::Auto` 会根据锚点空间选择下拉菜单或对话框，固定展示方式可显式传入 `Dropdown` 或 `Dialog`。

```rust
use minecraftui::*;

fn settings(ui: &mut Ui) {
    let volume = Signal::new(50_u8);
    ui.minecraft_layout("settings")
        .size((Length::Fill, Length::Fill))
        .scrollbar_placement(MinecraftScrollbarPlacement::OverlayWithTrack)
        .appbar("title", MinecraftAppbar::new().title("设置"))
        .start(|ui| {
            ui.minecraft_sidebar("nav")
                .width(Length::Auto)
                .min_width(144.0)
                .max_width(220.0)
                .bind_selection(Signal::new("audio".to_owned()))
                .items(vec![MinecraftListItem::new("audio", "音频")
                    .icon(MinecraftIconSet::Color, "sound-block")]);
        })
        .content(move |ui| {
            let level = volume.clone();
            let label = level.clone();
            ui.minecraft_setting_item("music")
                .title("音乐")
                .description("背景音乐")
                .value(Binding::derive(move || format!("{}%", label.get())))
                .content(move |ui| {
                    ui.minecraft_slider("level").frame(false).bind_value(level.clone());
                });
        });
}
```

### 侧栏、主区域和滚动条

`MinecraftLayout` 先测量顶栏和底栏，再将余下高度分给侧栏和主区。将单个 `MinecraftSidebar` 直接放入 `start` 或 `end` 时，默认展开宽度为 220。设置 `.width(Length::Auto)` 后，侧栏按当前语言的标题、图标、字号和间距测量宽度。显式 `start_width`、`end_width` 优先。正文空间不足 260 时，布局会依次尝试折叠右侧和左侧的自动停靠栏。

紧凑侧栏默认显示图标。`MinecraftSidebar::COMPACT_WIDTH` 为 56，包含 52 × 52 的平面图标行和两条宽 2 的边线。设置 `.compact_labels(true)` 后，名称显示在图标下方，长名称自动省略。`Raised` 样式隐藏分组标题下的分隔线，在条目与侧栏边框之间留出间距。建议配合 `.width(Length::Auto)`，让宽度跟随图标、字号和边距。独立侧栏使用 `.height(Length::Auto).max_height(460.0)` 即可在短列表时收缩，内容超出上限后滚动。

Gallery 用一列容纳导航和底部设置入口。外层列和上方导航使用 `.height(Length::Fill)`，下方设置入口按自身高度布局。只有上方导航绑定滚动位置，两段侧栏绑定同一个选中值。正文和侧栏使用 `OverlayWithTrack`。主页面的完整滑块绘制在已有的 12 逻辑像素右边距内，两侧页边距相等。[侧栏布局](apps/gallery/ui/src/showcase/sidebar.rs) · [页面布局](apps/gallery/ui/src/showcase/page.rs)

`MinecraftScrollView` 适合普通内容，`MinecraftVirtualScroll` 适合固定行高的大数据集。两者都支持 `.scrollbar(...)` 和 `.scrollbar_placement(...)`。`MinecraftLayout` 和 `MinecraftMain` 也能设置正文滚动条的位置。侧栏与正文可分别绑定 `Signal<f32>` 保存滚动位置。

| 配置 | 行为 |
| --- | --- |
| `MinecraftScrollbarMode::Auto` | 默认在滚动时显示，停止后稍作停留再淡出 |
| `MinecraftScrollbarMode::Always` | 常驻显示 |
| `MinecraftScrollbarMode::Hidden` | 隐藏滚动条并释放槽位，仍能滚动 |
| `MinecraftScrollbarPlacement::Reserved` | 普通视口的默认布局。为子控件右侧预留稳定的滚动槽，避免淡出时文字重新换行 |
| `MinecraftScrollbarPlacement::Overlay` | 细滑块绘制在内容上方，宽度为 4，距右边缘 2。可见滑块接收拖动 |
| `MinecraftScrollbarPlacement::OverlayWithTrack` | 在内容上方绘制 `Reserved` 的完整轨道和立体滑块。轨道宽 6，滑块宽 12。可点击轨道或拖动滑块，淡出后点击交给下方内容 |

普通滚动视图默认透明无框，需要面框时设置 `.frame(true)`。`MinecraftAppbarIcon` 的默认边长跟随顶栏操作区高度，`.icon_size(...)` 单独控制内部图标尺寸。通过 `MinecraftAppbar::action_height()` 可读取扣除底边后的操作区高度。

### 列表与多页面对话框

`MinecraftSettingItem` 适合单个设置项，`trailing` 放开关，`content` 放通栏滑块。`MinecraftList` 统一管理一组行的选择、事件和分隔线。平面行的 `Full` 分隔线横跨整行，`Inset` 从正文起点开始，`None` 隐藏分隔线。切换选中项时分隔线的长度保持稳定。立体行通过 `.style(MinecraftListStyle::Raised)` 启用。

```rust
use minecraftui::*;

fn audio_list(ui: &mut Ui) {
    let volume = Signal::new(65_u8);
    let value = volume.clone();
    let music = MinecraftListItem::new("music", "音乐音量")
        .content(move |ui| {
            let value = value.clone();
            ui.minecraft_text("caption")
                .text(Binding::derive(move || format!("音乐音量  {}%", value.get())));
        })
        .bottom_content(move |ui| {
            ui.minecraft_slider("level").frame(false).bind_value(volume.clone());
        });
    ui.minecraft_list("audio")
        .divider(MinecraftListDivider::Full)
        .items(vec![music, MinecraftListItem::new("output", "输出设备")]);
}
```

`MinecraftDialog` 的 `.surface_size(640.0, 460.0)` 设置面板首选宽高，构造函数的 `viewport` 提供整个窗口的可用尺寸。默认 `MinecraftDialogScrollMode::Auto` 固定标题和底部操作，正文独立滚动。嵌套有独立滚动区的页面时，使用 `.scroll_mode(MinecraftDialogScrollMode::Disabled)` 并给内部布局设置 `.height(Length::Fill)`。

多页示例用 `ui.row` 将侧栏与右侧页面并排。宽屏和窄屏均用侧栏切换「通用」和「音频」。「通用」页顶部的 `MinecraftButtonTabs` 切换「世界」和「显示」两个子页，正文直接放入按钮选项卡的无框内容区。各页使用 `MinecraftMain` 管理滚动位置，两级选中值和输入值保存在切页闭包外，返回页面时即可复用状态。[多页对话框示例](apps/gallery/ui/src/showcase/pages/overlays/dialog.rs)

### 输入、缩放与绘制

- `Scene::set_ui_scale` 调整画面和输入坐标，`Scene::set_font_scale` 单独调整已接入的文字。两者默认为 `1.0`。宿主先按设备密度换算逻辑坐标。
- 鼠标和笔使用 `pointer_at`，手指使用 `touch_at`。小控件周围的空白可以用于扩展至 44 逻辑像素的触摸目标。方向键在可用控件间移动，滑块沿自身方向调值。Windows 支持 XInput，Android 支持方向键和手柄确认、返回。
- `Scene::semantics()` 按需提供当前可见的角色、名称、状态和边界。`activate_semantic`、`adjust_semantic` 按稳定路径执行操作。Android Gallery 将它们映射到 TalkBack 虚拟节点。[读屏接入](apps/gallery/android/app/src/main/kotlin/GalleryAccessibility.kt)
- 桌面宿主通过 `RetainedFrame` 保留像素并复用上一帧命令，复杂变换、尺寸变化和缓存失效时会重绘整帧。移动端使用宿主提供的当前缓冲区完整绘制。[桌面绘制](core/render/skia/src/retained.rs)

### 组合控件、主题与多语言

插槽是父控件留给调用者声明子界面的区域。例如 `.content(|ui| { ... })` 定义正文，`.right_content(76.0, |ui| { ... })` 在列表行右边放一个可以单独点击的开关。直接构造 `MinecraftListItem` 时需要导入 `MinecraftListItemExt`。闭包可能再次执行，需跨重组保存的状态应由外层信号或 `cx.state` 持有。

自定义组合控件实现 `Component::render`，用 `ui.component("id", component)` 挂载。图元通过 `ElementExt` 提供固有尺寸和绘制，交互可通过 `Element::with_activation` 等接口声明。`cx.effect` 可在依赖变化或卸载时清理资源。[设置项实现](components/src/minecraft_setting_item.rs) · [元素契约](core/runtime/src/element.rs)

`OreUiTheme` 在子树内覆盖 ARGB 颜色，`MinecraftDefaultsProvider` 提供控件默认配置。`MinecraftLocaleProvider` 可注册 `messages` 或共享 `Catalog`。`language` 切换文案语言，`fallback` 决定缺失翻译时使用的语言。图标入口支持 `mc-`、`mc-key-` 和 `mc-x-` 前缀。控件通过 `Sound` 请求播放音效，宿主消费 `take_sound()`。[主题](components/src/oreui_theme.rs) · [多语言示例](apps/gallery/ui/src/showcase/pages/configuration/locale_provider.rs) · [图标](components/src/minecraft_icon.rs)

`MinecraftThemeColors` 中的 `text_secondary` 控制说明文字，`surface_selected` 控制导航选中底色，`track`、`track_fill` 和 `thumb` 分别控制滑轨、填充和滑块。控件显式设置的颜色优先。

## 控件 API

点击分类或控件名称后展开条目。各示例默认已 `use minecraftui::*;`，放在接收 `ui: &mut Ui` 的函数内即可。表格列出 `Ui` 的构造参数以及每个控件专属的 Builder 方法。缺省值以默认主题和默认配置为准。`未指定` 表示调用方可省略，由控件按上下文决定。`Binding<T>` 用于读取，`Signal<T>` 支持双向更新。

<!-- minecraftui-api:start -->

| 分类 | 74 个控件与配置入口 |
| --- | --- |
| [基础控件](#group-basic) | [按钮](#api-MinecraftButton) · [开关](#api-MinecraftSwitch) · [滑块](#api-MinecraftSlider) · [图标](#api-MinecraftIcon) · [图标选中动画](#api-MinecraftIconFrame) · [分隔线](#api-MinecraftDivider) · [文本](#api-MinecraftText) · [格式文本](#api-MinecraftFormattedText) · [链接](#api-MinecraftLink) |
| [卡片组件](#group-cards) | [卡片](#api-MinecraftCard) · [卡片条目](#api-MinecraftCardItem) · [卡片标题](#api-MinecraftCardTitle) · [卡片副标题](#api-MinecraftCardSubtitle) · [卡片正文](#api-MinecraftCardText) · [卡片操作区](#api-MinecraftCardActions) |
| [表单与输入](#group-forms) | [表单](#api-MinecraftForm) · [表单字段](#api-MinecraftFormField) · [单行输入框](#api-MinecraftTextField) · [多行文本域](#api-MinecraftTextarea) · [选择器](#api-MinecraftSelect) · [自动补全](#api-MinecraftAutocomplete) · [复选框](#api-MinecraftCheckbox) · [单选项](#api-MinecraftRadio) · [单选组](#api-MinecraftRadioGroup) · [文件输入](#api-MinecraftFileInput) · [数值输入框](#api-MinecraftNumberInput) |
| [导航](#group-navigation) | [选项卡](#api-MinecraftTabs) · [按钮选项卡](#api-MinecraftButtonTabs) · [侧边栏](#api-MinecraftSidebar) · [列表](#api-MinecraftList) · [列表项](#api-MinecraftListItem) · [面包屑](#api-MinecraftBreadcrumbs) · [分页](#api-MinecraftPagination) · [折叠面板](#api-MinecraftExpansionPanel) · [折叠面板组](#api-MinecraftExpansionPanels) · [步骤导航](#api-MinecraftStepper) |
| [布局与滚动](#group-layout) | [应用容器](#api-MinecraftApp) · [应用布局](#api-MinecraftLayout) · [设置分区](#api-MinecraftSection) · [设置项](#api-MinecraftSettingItem) · [主体区域](#api-MinecraftMain) · [容器](#api-MinecraftContainer) · [栅格行](#api-MinecraftRow) · [栅格列](#api-MinecraftCol) · [留白](#api-MinecraftSpacer) · [面板](#api-MinecraftPanel) · [应用栏](#api-MinecraftAppbar) · [顶栏按钮](#api-MinecraftAppbarButton) · [顶栏图标按钮](#api-MinecraftAppbarIcon) · [标题栏](#api-MinecraftHeader) · [抽屉](#api-MinecraftDrawer) · [滚动视图](#api-MinecraftScrollView) · [虚拟滚动](#api-MinecraftVirtualScroll) |
| [数据展示](#group-data) | [表格](#api-MinecraftTable) · [数据表格](#api-MinecraftDataTable) · [头像](#api-MinecraftAvatar) · [徽标](#api-MinecraftBadge) · [标签块](#api-MinecraftChip) · [皮肤查看器](#api-MinecraftSkinViewer) |
| [浮层与对话框](#group-overlays) | [浮层](#api-MinecraftOverlay) · [对话框](#api-MinecraftDialog) · [确认对话框](#api-MinecraftConfirm) · [菜单](#api-MinecraftMenu) · [悬停提示](#api-MinecraftTooltip) |
| [状态反馈](#group-feedback) | [提示条](#api-MinecraftAlert) · [临时消息条](#api-MinecraftSnackbar) · [进度条](#api-MinecraftProgress) · [加载指示器](#api-MinecraftSpinner) · [骨架屏](#api-MinecraftSkeleton) · [加载遮罩](#api-MinecraftLoadingMask) · [通知宿主](#api-MinecraftPopHost) |
| [界面配置](#group-configuration) | [默认属性](#api-MinecraftDefaultsProvider) · [语言配置](#api-MinecraftLocaleProvider) · [Ore UI 主题](#api-OreUiTheme) |

<a id="group-basic"></a>

### 基础控件

<a id="api-MinecraftButton"></a>
<details>
<summary><strong>按钮 · MinecraftButton</strong></summary>

触发一次操作，带有 Ore UI 按压反馈，也可展示自定义内容。 icon 添加居中图标，icon_size 约束图标边长，默认 24。按下时图标和文字一起下沉。content 可自定义内容。style 可选 Gray、Green、Red、Realms 和 Plain，color 覆盖面色。size(OreUiSize::Medium) 设置宽高，font_size 设置字号。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/button.rs)

- `ui.minecraft_button(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `content` | 插槽 | `compose: impl FnOnce(&mut Ui)` | 未设置 |
| `text` | 属性 | `text: impl Into<Binding<String>>` | 未指定 |
| `icon` | 属性 | `name: impl Into<Binding<String>>` | 未指定 |
| `icon_size` | 属性 | `size: f32` | 24 |
| `font_size` | 属性 | `size: f32` | 17 |
| `style` | 属性 | `style: MinecraftButtonStyle` | Gray |
| `color` | 属性 | `color: impl Into<Binding<u32>>` | 随样式 |
| `disabled` | 属性 | `disabled: impl Into<Binding<bool>>` | false |
| `on_activate` | 事件 | `callback: impl FnMut(InputSource) + 'static` | 无回调 |

```rust
ui.minecraft_button("save")
    .text("Save")
    .icon("save")
    .icon_size(24.0)
    .style(MinecraftButtonStyle::Green);
```

</details>

<a id="api-MinecraftSwitch"></a>
<details>
<summary><strong>开关 · MinecraftSwitch</strong></summary>

切换音效、坐标显示等可持续生效的布尔设置。 用 bind_checked 双向同步布尔信号。readonly 保留当前状态并禁止操作。on_change 会报告旧状态和新状态。放入列表插槽时可以用 frame(false) 隐藏面框。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/switch.rs)

- `ui.minecraft_switch(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `frame` | 属性 | `frame: bool` | true |
| `text` | 属性 | `text: impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `size: f32` | 17 |
| `disabled` | 属性 | `disabled: impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `readonly: impl Into<Binding<bool>>` | false |
| `bind_checked` | 绑定 | `checked: Signal<bool>` | 内部状态 |
| `on_change` | 事件 | `callback: impl FnMut(ValueChange<bool>) + 'static` | 无回调 |

```rust
let sounds = Signal::new(true);
ui.minecraft_switch("sound")
    .text("Sound effects")
    .bind_checked(sounds);
```

</details>

<a id="api-MinecraftSlider"></a>
<details>
<summary><strong>滑块 · MinecraftSlider</strong></summary>

在指定范围内连续调节数值，或在松手时吸附到离散档位。 range 设置范围，segments 设置区间数。vertical 使最小值位于底部，color 修改填充段配色。frame(false) 隐藏轨道外的面框，on_commit 报告用户提交值。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/slider.rs)

- `ui.minecraft_slider(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `frame` | 属性 | `frame: bool` | true |
| `range` | 属性 | `range: RangeInclusive<u8>` | 0..=100 |
| `segments` | 属性 | `count: u8` | 连续 |
| `disabled` | 属性 | `disabled: impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `readonly: impl Into<Binding<bool>>` | false |
| `vertical` | 属性 | `vertical: bool` | false |
| `color` | 属性 | `color: u32` | 随样式 |
| `bind_value` | 绑定 | `Signal<u8>` | 范围下限 |
| `on_commit` | 事件 | `callback: impl FnMut(ValueChange<u8>) + 'static` | 无回调 |

```rust
let distance = Signal::new(50_u8);
ui.minecraft_slider("distance")
    .range(0..=100)
    .segments(4)
    .bind_value(distance);
ui.minecraft_slider("music")
    .size((56.0, 180.0))
    .vertical(true)
    .color(0xff2e6be5);
```

</details>

<a id="api-MinecraftIcon"></a>
<details>
<summary><strong>图标 · MinecraftIcon</strong></summary>

按名称绘制 Normal、Key 或 Color 资源组中的图标。 minecraft_named_icon 识别 mc-、mc-key- 和 mc-x- 前缀。minecraft_svg_icon 接收 SVG 路径数据，view_box 设置坐标范围，pixel_size 设置光栅分辨率，icon_size 设置显示大小。普通与自定义图标支持 color。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/icon.rs)

- `ui.minecraft_icon(id: impl Into<String>, set: MinecraftIconSet, name: impl Into<Binding<String>>)`
- `ui.minecraft_named_icon(id: impl Into<String>, name: impl Into<Binding<String>>)`
- `ui.minecraft_svg_icon(id: impl Into<String>, path: impl Into<Arc<str>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `color` | 属性 | `impl Into<Binding<u32>>` | 随样式 |
| `view_box` | 属性 | `Bounds` | 0, 0, 24, 24 |
| `pixel_size` | 属性 | `u16` | 24 |
| `icon_size` | 属性 | `size: f32` | 24 |

```rust
ui.minecraft_named_icon("ok", "mc-check-white")
    .icon_size(20.0)
    .color(0xff90e568);
ui.minecraft_svg_icon("triangle", "M12 2L2 22h20L12 2Z")
    .pixel_size(8)
    .icon_size(48.0);
```

</details>

<a id="api-MinecraftIconFrame"></a>
<details>
<summary><strong>图标选中动画 · MinecraftIconFrame</strong></summary>

图标进入选中状态时，两段白线沿图标边缘播放一次。 icon 设置资源，size 设置外部布局，icon_size 约束内部图标边长，默认 24。selected 从未选中切为选中时，白色轨迹沿实际图标边缘播放一次。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/icon_frame.rs)

- `ui.minecraft_icon_frame(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `icon` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `selected` | 属性 | `impl Into<Binding<bool>>` | false |

```rust
let selected = Signal::new(false);
let active = selected.clone();
ui.minecraft_icon_frame("worlds")
    .icon("mc-x-ui-menu-worlds-tab")
    .icon_size(40.0)
    .size((48.0, 48.0))
    .selected(Binding::derive(move || active.get()));
ui.minecraft_button("switch_selection")
    .text("Switch selection")
    .on_activate(move |_| { selected.set(!selected.get()); });
```

</details>

<a id="api-MinecraftDivider"></a>
<details>
<summary><strong>分隔线 · MinecraftDivider</strong></summary>

在相邻界面区域之间绘制横向或纵向分隔线。 在并列区域间使用 vertical。纯视觉分隔可设置 decorative，color 接收 ARGB 颜色值。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/divider.rs)

- `ui.minecraft_divider(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `color` | 属性 | `u32` | 随样式 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `vertical` | 属性 | `bool` | false |
| `decorative` | 属性 | `bool` | true |

```rust
ui.minecraft_divider("section_rule")
    .decorative(true)
    .color(0xff737476);
```

</details>

<a id="api-MinecraftText"></a>
<details>
<summary><strong>文本 · MinecraftText</strong></summary>

显示纯文本，支持响应式文案、自动换行和自定义颜色。 text 接收字符串或绑定。wrap(true) 根据可用宽度换行，默认单行省略。font_size 使用逻辑像素，color 使用 ARGB 颜色值。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/text.rs)

- `ui.minecraft_text(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `wrap` | 属性 | `enabled: bool` | false |
| `text` | 属性 | `text: impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `size: f32` | 17 |
| `color` | 属性 | `color: u32` | 随样式 |
| `disabled` | 属性 | `disabled: impl Into<Binding<bool>>` | false |

```rust
ui.minecraft_text("title")
    .text("World settings")
    .font_size(22.0)
    .color(0xffffffff);
```

</details>

<a id="api-MinecraftFormattedText"></a>
<details>
<summary><strong>格式文本 · MinecraftFormattedText</strong></summary>

解析 Minecraft 的 § 格式码，应用颜色和文字样式。 edition 选择 Java 或 Bedrock 的解析规则，reduced_motion 可关闭乱码动画。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/formatted_text.rs)

- `ui.minecraft_formatted_text(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 17 |
| `color` | 属性 | `u32` | 随样式 |
| `edition` | 属性 | `MinecraftFormatEdition` | Java |
| `reduced_motion` | 属性 | `impl Into<Binding<bool>>` | false |

```rust
ui.minecraft_formatted_text("mode")
    .text("§aSurvival §lEnabled")
    .edition(MinecraftFormatEdition::Bedrock)
    .reduced_motion(true);
```

</details>

<a id="api-MinecraftLink"></a>
<details>
<summary><strong>链接 · MinecraftLink</strong></summary>

用下划线文本表示导航、打开帮助等操作。 由 on_click 决定如何打开目标。目标不可用时通过 disabled 停止交互。 [查看展示源码](apps/gallery/ui/src/showcase/pages/basic/link.rs)

- `ui.minecraft_link(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 16 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `on_click` | 事件 | `impl FnMut() + 'static` | 无回调 |

```rust
ui.minecraft_link("help")
    .text("Help")
    .on_click(|| { /* Open help */ });
```

</details>

<a id="group-cards"></a>

### 卡片组件

<a id="api-MinecraftCard"></a>
<details>
<summary><strong>卡片 · MinecraftCard</strong></summary>

将相关信息和操作聚合为紧凑卡片。 静态卡片在 content 中组合 CardItem、CardText 与 CardActions。clickable 启用整卡激活。href 或 to 将目标交给 on_navigate，由宿主处理。disabled 阻止整卡激活。 [查看展示源码](apps/gallery/ui/src/showcase/pages/cards/card.rs)

- `ui.minecraft_card(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `clickable` | 属性 | `bool` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `href` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `to` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `on_click` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `on_navigate` | 事件 | `impl FnMut(&str) + 'static` | 无回调 |
| `title_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `subtitle_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `body_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `gap` | 属性 | `f32` | 0 |
| `prepend` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `title` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `subtitle` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `append` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `item` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `text` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `actions` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_card("realm").content(|ui| {
    ui.minecraft_card_item("header")
        .title_text("Realm save")
        .subtitle_text("Last played today at 18:40")
        .prepend(|ui| { ui.minecraft_named_icon("star", "mc-star"); });
    ui.minecraft_card_text("body").text("Experimental gameplay");
    ui.minecraft_card_actions("actions").content(|ui| {
        ui.minecraft_button("play").text("Enter");
    });
});
ui.minecraft_card("site").href("https://example.com")
    .title_text("Link card")
    .on_navigate(|target| { /* Open target */ });
```

</details>

<a id="api-MinecraftCardItem"></a>
<details>
<summary><strong>卡片条目 · MinecraftCardItem</strong></summary>

在同一行组织标题、副标题和两侧的可选内容。 prepend 和 append 可放置图标、指示符或控件，并可单独设置宽度。 [查看展示源码](apps/gallery/ui/src/showcase/pages/cards/card.rs)

- `ui.minecraft_card_item(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `subtitle_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `prepend_width` | 属性 | `f32` | 未指定 |
| `append_width` | 属性 | `f32` | 未指定 |
| `prepend` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `title` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `subtitle` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `append` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_card_item("world_identity")
    .title_text("Forest")
    .subtitle_text("Survival")
    .prepend(|ui| { ui.minecraft_icon("world", MinecraftIconSet::Normal, "world"); });
```

</details>

<a id="api-MinecraftCardTitle"></a>
<details>
<summary><strong>卡片标题 · MinecraftCardTitle</strong></summary>

显示卡片或卡片条目的主标题。 用 text 设置标准标题，可通过 font_size 调整强调程度，或用 content 提供自定义内容。 [查看展示源码](apps/gallery/ui/src/showcase/pages/cards/card.rs)

- `ui.minecraft_card_title(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 18 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_card_title("title")
    .text("Forest world")
    .font_size(20.0);
```

</details>

<a id="api-MinecraftCardSubtitle"></a>
<details>
<summary><strong>卡片副标题 · MinecraftCardSubtitle</strong></summary>

在卡片标题下方显示次要信息。 用 text 与 font_size 设置纯文字副标题，content 可声明任意子元素。 [查看展示源码](apps/gallery/ui/src/showcase/pages/cards/card.rs)

- `ui.minecraft_card_subtitle(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 13 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_card_subtitle("mode")
    .text("Survival")
    .font_size(13.0);
```

</details>

<a id="api-MinecraftCardText"></a>
<details>
<summary><strong>卡片正文 · MinecraftCardText</strong></summary>

按卡片正文的间距展示说明文字或自定义内容。 作为卡片首个区域时可启用 leading。text 设置纯文本，content 用于自定义子控件。 [查看展示源码](apps/gallery/ui/src/showcase/pages/cards/card.rs)

- `ui.minecraft_card_text(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 15 |
| `leading` | 属性 | `bool` | false |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_card_text("description")
    .text("Seed: 42")
    .leading(true);
```

</details>

<a id="api-MinecraftCardActions"></a>
<details>
<summary><strong>卡片操作区 · MinecraftCardActions</strong></summary>

在独立的按钮行中排列卡片操作。 通过 content 放置按钮或链接。操作区位于卡片顶部时可设置 leading 调整间距。 [查看展示源码](apps/gallery/ui/src/showcase/pages/cards/card.rs)

- `ui.minecraft_card_actions(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `leading` | 属性 | `bool` | false |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_card_actions("actions")
    .content(|ui| {
        ui.minecraft_button("play").text("Play");
        ui.minecraft_button("edit").text("Edit");
    });
```

</details>

<a id="group-forms"></a>

### 表单与输入

<a id="api-MinecraftForm"></a>
<details>
<summary><strong>表单 · MinecraftForm</strong></summary>

统一处理一组输入控件的字段校验、提交和重置。 field 注册字段信号和规则，validate_on 设置触发时机，actions 提供提交及重置操作。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/form.rs)

- `ui.minecraft_form(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `bind` | 绑定 | `MinecraftFormHandle` | 内部状态 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `validate_on` | 属性 | `MinecraftValidateOn` | Input |
| `fast_fail` | 属性 | `bool` | false |
| `on_submit` | 事件 | `impl FnMut(MinecraftFormResult) + 'static` | 无回调 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `field<T: Clone + PartialEq + 'static>` | 属性 | `id: impl Into<String>, value: Signal<T>, initial: T, validate: impl Fn(&T) -> Option<String> + 'static` | 未设置 |
| `actions` | 插槽 | `compose: impl Fn(MinecraftFormActions, &mut Ui) + 'static` | 未设置 |

```rust
let name = Signal::new(String::new());
let field = name.clone();
ui.minecraft_form("world")
    .validate_on(MinecraftValidateOn::Submit)
    .field("name", name, String::new(), |value| {
        value.is_empty().then(|| "Enter a name".to_owned())
    })
    .content(move |ui| {
        ui.minecraft_text_field("name").bind_text(field.clone());
    })
    .actions(|form, ui| {
        ui.minecraft_button("submit").text("Submit").on_activate(move |_| {
            form.submit();
        });
    });
```

</details>

<a id="api-MinecraftFormField"></a>
<details>
<summary><strong>表单字段 · MinecraftFormField</strong></summary>

为输入控件组合标签、说明和校验反馈。 name 关联表单校验结果。required 显示必填标记，content 放置实际输入控件。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/form_field.rs)

- `ui.minecraft_form_field(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `name` | 属性 | `impl Into<String>` | 未指定 |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `description` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `hint` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `error` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `success` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `required` | 属性 | `impl Into<Binding<bool>>` | false |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_form_field("world_name")
    .name("name")
    .label("World name")
    .required(true)
    .hint("Enter a unique name")
    .content(|ui| { ui.minecraft_text_field("input"); });
```

</details>

<a id="api-MinecraftTextField"></a>
<details>
<summary><strong>单行输入框 · MinecraftTextField</strong></summary>

编辑单行文本，支持键盘输入、光标导航和校验反馈。 bind_text 同步文本。filter 限制字符类型，password 隐藏输入内容。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/text_field.rs)

- `ui.minecraft_text_field(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `placeholder` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 17 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `filter` | 属性 | `MinecraftTextFilter` | Text |
| `password` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_text` | 绑定 | `Signal<String>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<String>) + 'static` | 无回调 |
| `on_invalid_input` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `on_key` | 事件 | `impl FnMut(Key) -> bool + 'static` | 无回调 |
| `on_focus` | 事件 | `impl FnMut(bool) + 'static` | 无回调 |
| `on_blur` | 事件 | `impl FnMut() + 'static` | 无回调 |

```rust
let name = Signal::new(String::new());
ui.minecraft_text_field("world_name")
    .placeholder("World name")
    .bind_text(name);
```

</details>

<a id="api-MinecraftTextarea"></a>
<details>
<summary><strong>多行文本域 · MinecraftTextarea</strong></summary>

编辑包含换行的多行内容，输入区会跟随光标滚动。 rows 设置基础行数，max_length 限制输入长度，auto_grow 按显式换行增高。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/textarea.rs)

- `ui.minecraft_textarea(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `placeholder` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `rows` | 属性 | `usize` | 3 |
| `auto_grow` | 属性 | `impl Into<Binding<bool>>` | false |
| `max_length` | 属性 | `usize` | 不限 |
| `bind_text` | 绑定 | `Signal<String>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<String>) + 'static` | 无回调 |

```rust
ui.minecraft_textarea("notes")
    .placeholder("World notes")
    .rows(3)
    .max_length(120)
    .auto_grow(true);
```

</details>

<a id="api-MinecraftSelect"></a>
<details>
<summary><strong>选择器 · MinecraftSelect</strong></summary>

从锚定下拉列表或模态对话框中选择一项。选中项在右侧显示勾号。 presentation 默认 Auto，按触发器宽度与上下空间选择显示方式。Dropdown 固定为锚定列表，Dialog 固定为对话框，label 设置标题。icon_size 默认 24，选项可用 icon 和 icon_size 覆盖左侧图标。选中后更新绑定值并调用 on_change。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/select.rs)

- `ui.minecraft_select(id: impl Into<String>, value: Signal<Option<String>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `options` | 属性 | `impl Into<Binding<Vec<MinecraftSelectOption>>>` | 空 |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `placeholder` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `presentation` | 属性 | `MinecraftSelectPresentation` | Auto |
| `elevation` | 属性 | `u8` | 0 |
| `empty_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `on_change` | 事件 | `impl FnMut(ValueChange<Option<String>>) + 'static` | 无回调 |

```rust
let difficulty = Signal::new(Some("easy".to_owned()));
ui.minecraft_select("difficulty", difficulty)
    .label("Difficulty")
    .presentation(MinecraftSelectPresentation::Auto)
    .icon_size(24.0)
    .options(vec![
        MinecraftSelectOption::new("easy", "Easy").icon("mc-home").icon_size(18.0),
        MinecraftSelectOption::new("normal", "Normal").icon("mc-world"),
        MinecraftSelectOption::new("hard", "Hard").icon("mc-warning"),
    ]);
```

</details>

<a id="api-MinecraftAutocomplete"></a>
<details>
<summary><strong>自动补全 · MinecraftAutocomplete</strong></summary>

根据输入内容筛选建议，在选中建议后提交它的值。 用 on_search 监听查询词，自行筛选时启用 no_filter。MinecraftSelectOption.icon 提供建议图标，icon_size 设置默认边长，初始值为 24。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/autocomplete.rs)

- `ui.minecraft_autocomplete(id: impl Into<String>, value: Signal<Option<String>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `options` | 属性 | `impl Into<Binding<Vec<MinecraftSelectOption>>>` | 空 |
| `placeholder` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `empty_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `elevation` | 属性 | `u8` | 0 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `no_filter` | 属性 | `impl Into<Binding<bool>>` | false |
| `on_search` | 事件 | `impl FnMut(String) + 'static` | 无回调 |
| `on_change` | 事件 | `impl FnMut(ValueChange<Option<String>>) + 'static` | 无回调 |

```rust
ui.minecraft_autocomplete("biome", Signal::new(None))
    .placeholder("Search")
    .icon_size(20.0)
    .options(vec![MinecraftSelectOption::new("forest", "Forest").icon("mc-world")]);
```

</details>

<a id="api-MinecraftCheckbox"></a>
<details>
<summary><strong>复选框 · MinecraftCheckbox</strong></summary>

独立勾选一个选项，也可表示一组子项的半选状态。 bind_checked 同步选中值。indeterminate 表示部分选中，readonly 保持当前显示状态。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/checkbox.rs)

- `ui.minecraft_checkbox(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 17 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `indeterminate` | 属性 | `impl Into<Binding<bool>>` | false |
| `color` | 属性 | `u32` | 随样式 |
| `bind_checked` | 绑定 | `Signal<bool>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<bool>) + 'static` | 无回调 |

```rust
let coordinates = Signal::new(false);
ui.minecraft_checkbox("coordinates")
    .text("Show coordinates")
    .bind_checked(coordinates);
```

</details>

<a id="api-MinecraftRadio"></a>
<details>
<summary><strong>单选项 · MinecraftRadio</strong></summary>

表示互斥选项组中的一项，支持方形和 45° 菱形指示符。 为每项指定不同的 option 值，同组共享一个 bind_selection 信号。rotate(true) 使用菱形。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/radio.rs)

- `ui.minecraft_radio(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 17 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `color` | 属性 | `u32` | 随样式 |
| `rotate` | 属性 | `bool` | false |
| `option` | 属性 | `usize` | 0 |
| `bind_selection` | 绑定 | `Signal<usize>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<usize>) + 'static` | 无回调 |

```rust
let mode = Signal::new(0_usize);
ui.minecraft_radio("creative")
    .text("Creative")
    .rotate(true)
    .option(1)
    .bind_selection(mode);
```

</details>

<a id="api-MinecraftRadioGroup"></a>
<details>
<summary><strong>单选组 · MinecraftRadioGroup</strong></summary>

统一排列相互关联的单选项，并用一个信号记录选择。 options 声明选项，bind_selection 同步选择，direction 设置横向或纵向排列。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/radio.rs)

- `ui.minecraft_radio_group(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `options` | 属性 | `Vec<MinecraftRadioOption>` | 空 |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 17 |
| `direction` | 属性 | `MinecraftRadioGroupDirection` | Horizontal |
| `gap` | 属性 | `f32` | 10 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_selection` | 绑定 | `Signal<usize>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<usize>) + 'static` | 无回调 |

```rust
ui.minecraft_radio_group("modes")
    .options(vec![
        MinecraftRadioOption::new(0, "Survival"),
        MinecraftRadioOption::new(1, "Creative"),
    ])
    .bind_selection(Signal::new(0_usize));
```

</details>

<a id="api-MinecraftFileInput"></a>
<details>
<summary><strong>文件输入 · MinecraftFileInput</strong></summary>

通过宿主的系统选择器选取文件，并展示已选文件。 传入已接入宿主的选择器。accept 限制文件类型，multiple 允许多选，variant 调整呈现样式。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/file_input.rs)

- `ui.minecraft_file_input(id: impl Into<String>, picker: MinecraftFilePicker)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `bind_files` | 绑定 | `Signal<Vec<MinecraftSelectedFile>>` | 内部状态 |
| `accept` | 属性 | `impl Into<String>` | 未指定 |
| `variant` | 属性 | `MinecraftFileInputVariant` | Dropzone |
| `multiple` | 属性 | `bool` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `required` | 属性 | `bool` | false |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `description` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `hint` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `prompt` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `invalid_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `failure_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `required_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `on_change` | 事件 | `impl FnMut(ValueChange<Vec<MinecraftSelectedFile>>) + 'static` | 无回调 |

```rust
let picker = MinecraftFilePicker::default();
ui.minecraft_file_input("images", picker.clone())
    .accept(".png,.jpg")
    .multiple(true)
    .variant(MinecraftFileInputVariant::Compact);
```

</details>

<a id="api-MinecraftNumberInput"></a>
<details>
<summary><strong>数值输入框 · MinecraftNumberInput</strong></summary>

直接输入数值，也可通过加减按钮按步长调整。 bind_value 绑定可空数值，min 和 max 限定范围，step 设置每次调整量。 [查看展示源码](apps/gallery/ui/src/showcase/pages/forms/number_input.rs)

- `ui.minecraft_number_input(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `bind_value` | 绑定 | `Signal<Option<f64>>` | 内部状态 |
| `min` | 属性 | `f64` | −∞ |
| `max` | 属性 | `f64` | +∞ |
| `step` | 属性 | `f64` | 1 |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `description` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `hint` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `placeholder` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `required` | 属性 | `impl Into<Binding<bool>>` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `on_change` | 事件 | `impl FnMut(ValueChange<Option<f64>>) + 'static` | 无回调 |

```rust
ui.minecraft_number_input("count")
    .label("Item count")
    .min(0.0)
    .max(64.0)
    .step(4.0)
    .bind_value(Signal::new(Some(24.0)));
```

</details>

<a id="group-navigation"></a>

### 导航

<a id="api-MinecraftTabs"></a>
<details>
<summary><strong>选项卡 · MinecraftTabs</strong></summary>

通过水平或垂直选项卡栏在相关视图之间切换。 content 绘制当前选项内容，direction 设置方向，activation 决定何时提交键盘选择。MinecraftTabItem.icon 设置图标，icon_size 默认 24，可在单项中覆盖。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/tabs.rs)

- `ui.minecraft_tabs(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `items` | 属性 | `Vec<MinecraftTabItem>` | 空 |
| `direction` | 属性 | `MinecraftTabsDirection` | Horizontal |
| `activation` | 属性 | `MinecraftTabActivation` | Automatic |
| `nav_width` | 属性 | `f32` | 160 |
| `font_size` | 属性 | `f32` | 16 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_selection` | 绑定 | `Signal<String>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<String>) + 'static` | 无回调 |
| `content` | 插槽 | `compose: impl Fn(&str, &mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_tabs("game_mode")
    .icon_size(20.0)
    .items(vec![
        MinecraftTabItem::new("survival", "Survival").icon("mc-world"),
        MinecraftTabItem::new("creative", "Creative").icon("mc-star"),
    ])
    .content(|id, ui| { ui.minecraft_text("selected").text(id); });
```

</details>

<a id="api-MinecraftButtonTabs"></a>
<details>
<summary><strong>按钮选项卡 · MinecraftButtonTabs</strong></summary>

使用 Ore UI 按钮样式的选项卡切换视图。 items 声明选项，title 可选。style 可使用 MinecraftButtonTabsStyle::Black。MinecraftTabItem 可指定图标、边长和面色。icon_size 默认 24。启用 icon_selection_trail 后，切到带图标的选项时播放白色轨迹。bind_selection 共享选中值，content 绘制面板。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/button_tabs.rs)

- `ui.minecraft_button_tabs(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `items` | 属性 | `Vec<MinecraftTabItem>` | 空 |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `style` | 属性 | `MinecraftButtonTabsStyle` | Default |
| `icon_selection_trail` | 属性 | `bool` | false |
| `activation` | 属性 | `MinecraftTabActivation` | Automatic |
| `font_size` | 属性 | `f32` | 16 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_selection` | 绑定 | `Signal<String>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<String>) + 'static` | 无回调 |
| `content` | 插槽 | `compose: impl Fn(&str, &mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_button_tabs("inventory")
    .title("Inventory")
    .style(MinecraftButtonTabsStyle::Black)
    .icon_size(28.0)
    .items(vec![
        MinecraftTabItem::new("worlds", "Worlds").icon("mc-x-ui-menu-worlds-tab"),
        MinecraftTabItem::new("servers", "Servers").icon("mc-x-ui-menu-server-tab"),
    ])
    .icon_selection_trail(true);
```

</details>

<a id="api-MinecraftSidebar"></a>
<details>
<summary><strong>侧边栏 · MinecraftSidebar</strong></summary>

分组展示导航项，支持展开、紧凑图文、纯图标和独立滚动。 items 位于 groups 之前，bind_selection 共享选中值，on_change 报告条目和输入来源。width(Length::Auto) 按图标、文字和边距测量宽度。height(Length::Auto) 配合 max_height 让短列表按内容收缩，超出上限后独立滚动。内置 OverlayWithTrack 在内容上方显示完整轨道和滑块，展开和收起时均保留整行宽度。style 默认 Flat，Raised 隐藏分组标题下的分隔线，并在条目与侧栏外框之间留出间距。selection_style 默认 Fill，可选 Outline 或 LeadingAccent。compact(true) 收起侧栏，compact_labels(true) 在图标下方居中显示名称，过长时自动省略。icon_size 默认 24，单项可覆盖。icon_selection_trail(true) 开启选中轨迹。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/sidebar.rs)

- `ui.minecraft_sidebar(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `style` | 属性 | `MinecraftListStyle` | Flat |
| `items` | 属性 | `Vec<MinecraftListItem>` | 空 |
| `groups` | 属性 | `Vec<MinecraftSidebarGroup>` | 空 |
| `icon_selection_trail` | 属性 | `bool` | false |
| `compact` | 属性 | `impl Into<Binding<bool>>` | false |
| `compact_labels` | 属性 | `impl Into<Binding<bool>>` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `selection_style` | 属性 | `MinecraftListSelectionStyle` | Fill |
| `bind_selection` | 绑定 | `Signal<String>` | 内部状态 |
| `viewport_height` | 属性 | `impl Into<Binding<f32>>` | 由布局分配 |
| `bind_scroll_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(MinecraftListEvent) + 'static` | 无回调 |

```rust
let selected = Signal::new("home".to_owned());
ui.minecraft_sidebar("navigation")
    .width(Length::Auto)
    .max_width(230.0)
    .compact(true)
    .compact_labels(true)
    .icon_size(28.0)
    .icon_selection_trail(true)
    .items(vec![
        MinecraftListItem::new("home", "Home")
            .icon(MinecraftIconSet::Color, "mc-x-ui-menu-worlds-tab"),
    ])
    .groups(vec![MinecraftSidebarGroup::new(
        "pages", "Pages",
        vec![MinecraftListItem::new("icons", "Icons")
            .icon(MinecraftIconSet::Color, "mc-x-ui-menu-server-tab")],
    )])
    .style(MinecraftListStyle::Flat)
    .selection_style(MinecraftListSelectionStyle::Fill)
    .height(Length::Auto)
    .max_height(360.0)
    .bind_selection(selected)
    .on_change(|event| { /* Navigate to event.value */ });
```

</details>

<a id="api-MinecraftList"></a>
<details>
<summary><strong>列表 · MinecraftList</strong></summary>

纵向排列条目，可按需使用单选或多选。 每个条目的 value 在列表内需唯一且稳定。style 可选 Flat 或 Raised。平面列表的 divider 默认 None，Full 横跨整行，Inset 始终从正文起点绘制。icon_size 默认 24。bind_single 使用 MinecraftRadio，可用 show_radio(false) 隐藏标记。bind_multiple 使用 MinecraftCheckbox。点击标记或整行均由列表更新选择并触发一次 on_change。selection_style 可选 Outline、LeadingAccent 或 Fill。可在条目的 right_content 放开关，在 bottom_content 放通栏滑块。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/list.rs)

- `ui.minecraft_list(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `style` | 属性 | `MinecraftListStyle` | Flat |
| `divider` | 属性 | `MinecraftListDivider` | None |
| `items` | 属性 | `Vec<MinecraftListItem>` | 空 |
| `mode` | 属性 | `MinecraftListMode` | None |
| `show_radio` | 属性 | `bool` | true |
| `compact` | 属性 | `bool` | false |
| `selection_style` | 属性 | `MinecraftListSelectionStyle` | Outline |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_single` | 绑定 | `Signal<String>` | 内部状态 |
| `bind_multiple` | 绑定 | `Signal<Vec<String>>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(MinecraftListEvent) + 'static` | 无回调 |

```rust
use minecraftui::MinecraftListItemExt;

ui.minecraft_list("worlds")
    .icon_size(20.0)
    .style(MinecraftListStyle::Flat)
    .divider(MinecraftListDivider::Full)
    .items(vec![
        MinecraftListItem::new("forest", "Forest").icon(MinecraftIconSet::Normal, "world"),
        MinecraftListItem::new("desert", "Desert").icon(MinecraftIconSet::Normal, "star").icon_size(24.0),
    ])
    .bind_single(Signal::new("forest".to_owned()));

let volume = Signal::new(65_u8);
ui.minecraft_list("audio")
    .items(vec![MinecraftListItem::new("music", "Music")
        .bottom_content(move |ui| {
            ui.minecraft_slider("volume").frame(false).bind_value(volume.clone());
        })]);
```

</details>

<a id="api-MinecraftListItem"></a>
<details>
<summary><strong>列表项 · MinecraftListItem</strong></summary>

以文本及可选图标表示一个可导航或选择的列表行。 label 和 subtitle 自动换行。icon 和 icon_right 设置两侧图标，icon_size 可覆盖列表或侧栏设定的边长，默认 24。left_content 和 right_content 可放独立操作，窄屏时右侧操作可换到下一行。用 content 自定义正文，或用 bottom_content 在下方放置通栏滑块、进度条等控件。直接构造列表项时导入 MinecraftListItemExt 使用这些插槽。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/list_item.rs)

- `ui.minecraft_list_item(id: impl Into<String>, value: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `style` | 属性 | `MinecraftListStyle` | 继承列表，独立时为 Flat |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `subtitle` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `interactive` | 属性 | `bool` | true |
| `compact` | 属性 | `bool` | false |
| `font_size` | 属性 | `f32` | 16 |
| `on_click` | 事件 | `impl FnMut(InputSource) + 'static` | 无回调 |
| `icon` | 属性 | `set: MinecraftIconSet, name: impl Into<Binding<String>>` | 未指定 |
| `icon_right` | 属性 | `set: MinecraftIconSet, name: impl Into<Binding<String>>` | 未指定 |
| `left_content` | 插槽 | `width: f32, compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `right_content` | 插槽 | `width: f32, compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `bottom_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_list_item("forest", "world_forest")
    .label("Forest")
    .subtitle("Survival")
    .icon(MinecraftIconSet::Normal, "world")
    .icon_size(28.0)
    .on_click(|_| { /* Open world */ });

ui.minecraft_list_item("usage", "storage")
    .label("Storage")
    .icon(MinecraftIconSet::Color, "storage")
    .content(|ui| {
        ui.minecraft_text("space").text("Storage  64 / 100 MB").wrap(true);
    })
    .bottom_content(|ui| {
        ui.minecraft_progress("used").value(64.0).show_value(false);
    });
```

</details>

<a id="api-MinecraftBreadcrumbs"></a>
<details>
<summary><strong>面包屑 · MinecraftBreadcrumbs</strong></summary>

按上级位置到当前位置的顺序显示导航路径。 按导航顺序传入 items，divider 设置分隔符。可在上级条目上注册导航回调。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/breadcrumbs.rs)

- `ui.minecraft_breadcrumbs(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `items` | 属性 | `Vec<MinecraftBreadcrumbItem>` | 空 |
| `divider` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 16 |
| `gap` | 属性 | `f32` | 8 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |

```rust
ui.minecraft_breadcrumbs("path")
    .items(vec![
        MinecraftBreadcrumbItem::new("home", "Home"),
        MinecraftBreadcrumbItem::new("worlds", "Worlds"),
    ])
    .divider("/");
```

</details>

<a id="api-MinecraftPagination"></a>
<details>
<summary><strong>分页 · MinecraftPagination</strong></summary>

在页面序列中切换，并保持当前页号可见。 length 设置总页数。bind_page 从 1 开始编号，show_first_last 显示首末页按钮。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/pagination.rs)

- `ui.minecraft_pagination(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `length` | 属性 | `usize` | 0 |
| `bind_page` | 绑定 | `Signal<usize>` | 内部状态 |
| `total_visible` | 属性 | `usize` | 7 |
| `show_first_last` | 属性 | `bool` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `rtl` | 属性 | `bool` | false |
| `available_width` | 属性 | `impl Into<Binding<f32>>` | 未指定 |
| `on_change` | 事件 | `impl FnMut(ValueChange<usize>) + 'static` | 无回调 |

```rust
ui.minecraft_pagination("pages")
    .length(12)
    .total_visible(5)
    .show_first_last(true)
    .bind_page(Signal::new(1_usize));
```

</details>

<a id="api-MinecraftExpansionPanel"></a>
<details>
<summary><strong>折叠面板 · MinecraftExpansionPanel</strong></summary>

从简短标题行展开相关详情。 default_open 设置初始状态，bind_open 允许外部控制。content 放置展开区内容。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/expansion_panel.rs)

- `ui.minecraft_expansion_panel(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `value` | 属性 | `impl Into<MinecraftExpansionValue>` | 未指定 |
| `gap` | 属性 | `f32` | 0 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `default_open` | 属性 | `bool` | false |
| `bind_open` | 绑定 | `Signal<bool>` | 内部状态 |
| `on_change` | 事件 | `impl FnMut(ValueChange<bool>) + 'static` | 无回调 |
| `title_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_expansion_panel("options")
    .title("World options")
    .default_open(true)
    .content(|ui| { ui.minecraft_text("seed").text("Seed"); });
```

</details>

<a id="api-MinecraftExpansionPanels"></a>
<details>
<summary><strong>折叠面板组 · MinecraftExpansionPanels</strong></summary>

统一控制一组折叠面板的展开与收起规则。 panel 添加子面板，multiple 允许同时展开，mandatory 保持至少一项展开。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/expansion_panel.rs)

- `ui.minecraft_expansion_panels(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `multiple` | 属性 | `bool` | false |
| `mandatory` | 属性 | `bool` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `readonly` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_open` | 绑定 | `Signal<Option<MinecraftExpansionValue>>` | 内部状态 |
| `bind_opens` | 绑定 | `Signal<Vec<MinecraftExpansionValue>>` | 内部状态 |
| `gap` | 属性 | `f32` | 4 |
| `on_change` | 事件 | `impl FnMut(ValueChange<Vec<MinecraftExpansionValue>>) + 'static` | 无回调 |
| `panel` | 属性 | `id: impl Into<String>, panel: MinecraftExpansionPanel` | 未指定 |

```rust
ui.minecraft_expansion_panels("settings")
    .multiple(true)
    .panel("general", MinecraftExpansionPanel::new().title("General"))
    .panel("video", MinecraftExpansionPanel::new().title("Video"));
```

</details>

<a id="api-MinecraftStepper"></a>
<details>
<summary><strong>步骤导航 · MinecraftStepper</strong></summary>

展示表单或引导流程的各个步骤。 linear 按顺序推进。每一步可单独设为可选或禁用。bind_step 同步当前步骤，content 接收当前步骤及其索引。 [查看展示源码](apps/gallery/ui/src/showcase/pages/navigation/stepper.rs)

- `ui.minecraft_stepper(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `items` | 属性 | `Vec<MinecraftStepperItem>` | 空 |
| `bind_step` | 绑定 | `Signal<Option<MinecraftStepperValue>>` | 内部状态 |
| `linear` | 属性 | `bool` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `available_width` | 属性 | `impl Into<Binding<f32>>` | 未指定 |
| `optional_label` | 属性 | `impl Into<Binding<String>>` | Optional |
| `previous_label` | 属性 | `impl Into<Binding<String>>` | Previous |
| `next_label` | 属性 | `impl Into<Binding<String>>` | Next |
| `on_change` | 事件 | `impl FnMut(ValueChange<Option<MinecraftStepperValue>>) + 'static` | 无回调 |
| `content` | 插槽 | `compose: impl Fn(&MinecraftStepperItem, usize, &mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_stepper("setup")
    .linear(true)
    .items(vec![
        MinecraftStepperItem::new("name", "Name"),
        MinecraftStepperItem::new("mode", "Mode").optional(true),
    ]);
```

</details>

<a id="group-layout"></a>

### 布局与滚动

<a id="api-MinecraftApp"></a>
<details>
<summary><strong>应用容器 · MinecraftApp</strong></summary>

为应用提供外层背景和统一的内容范围。 background 可显式设置，也可继承主题。gap 设置 content 中的子节点间距。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/app.rs)

- `ui.minecraft_app(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `background` | 属性 | `impl Into<Binding<u32>>` | 随样式 |
| `gap` | 属性 | `f32` | 0 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_app("game")
    .background(0xff242425_u32)
    .content(|ui| { ui.minecraft_text("screen").text("Worlds"); });
```

</details>

<a id="api-MinecraftLayout"></a>
<details>
<summary><strong>应用布局 · MinecraftLayout</strong></summary>

统筹应用栏、侧栏区域和可滚动的主区域。 用 height(Length::Fill) 填充窗口，或指定固定高度。顶栏和底部插槽自动测量，start、end 与主内容共享剩余高度。start_width 和 end_width 设置两侧宽度。侧栏与正文独立滚动。scrollbar_placement 控制正文滚动条，默认 Reserved。Overlay 和 OverlayWithTrack 均让正文使用全宽，后者与侧栏一样显示完整轨道和立体滑块。viewport_height 可绑定动态总高度。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/layout.rs)

- `ui.minecraft_layout(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `scrollbar_placement` | 属性 | `MinecraftScrollbarPlacement` | Reserved |
| `start_width` | 属性 | `f32` | 220，支持侧栏自动测量 |
| `end_width` | 属性 | `f32` | 220，支持侧栏自动测量 |
| `top_height` | 属性 | `f32` | 按内容测量 |
| `bottom_height` | 属性 | `f32` | 按内容测量 |
| `viewport_height` | 属性 | `impl Into<Binding<f32>>` | 未指定 |
| `bind_scroll_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `top` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `bottom` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `start` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `end` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `appbar` | 属性 | `id: impl Into<String>, appbar: MinecraftAppbar` | 未指定 |

```rust
ui.minecraft_layout("screen")
    .size((Length::Fill, Length::Fill))
    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
    .appbar("top", MinecraftAppbar::new().title("Settings"))
    .start(|ui| {
        ui.minecraft_sidebar("nav")
            .width(Length::Auto)
            .max_width(220.0)
            .items(vec![MinecraftListItem::new("audio", "Audio")]);
    })
    .bottom(|ui| { ui.minecraft_text("status").text("Ready"); })
    .content(|ui| { ui.minecraft_text("body").text("Volume"); });
```

</details>

<a id="api-MinecraftSection"></a>
<details>
<summary><strong>设置分区 · MinecraftSection</strong></summary>

把一组设置放在共享标题与说明下。 title 与 description 会根据可用宽度换行。content 接收任意控件，gap 设置子项之间的距离。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/settings.rs)

- `ui.minecraft_section(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `description` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `gap` | 属性 | `f32` | 0 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_section("audio")
    .title("Audio")
    .description("Music and sound levels")
    .content(|ui| {
        ui.minecraft_setting_item("music")
            .title("Music")
            .content(|ui| { ui.minecraft_slider("level").frame(false); });
    });
```

</details>

<a id="api-MinecraftSettingItem"></a>
<details>
<summary><strong>设置项 · MinecraftSettingItem</strong></summary>

在一行中显示标题和右侧数值，下方放说明与操作控件。 value 可绑定滑块数值，content 放置通栏控件。trailing 放置开关等短操作，宽度不足时自动移到下方。divider(false) 隐藏底部分隔线。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/settings.rs)

- `ui.minecraft_setting_item(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `description` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `value` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `divider` | 属性 | `bool` | true |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `trailing` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
let volume = Signal::new(50_u8);
let label = volume.clone();
ui.minecraft_setting_item("volume")
    .title("Music")
    .value(Binding::derive(move || format!("{}%", label.get())))
    .content(move |ui| {
        ui.minecraft_slider("level").frame(false).bind_value(volume.clone());
    });
ui.minecraft_setting_item("background")
    .title("Background music")
    .trailing(|ui| { ui.minecraft_switch("enabled").width(76.0).frame(false); });
```

</details>

<a id="api-MinecraftMain"></a>
<details>
<summary><strong>主体区域 · MinecraftMain</strong></summary>

将主内容放到统一的边距或可滚动视口中。 offsets 设置正文四周留白。限定 height 后正文可滚动，scroll_height 可单独指定内部视口高度，bind_scroll_offset 共享滚动位置。scrollbar_placement 默认 Reserved，在右侧预留滚动槽。Overlay 覆盖显示细滑块，OverlayWithTrack 覆盖显示完整轨道和立体滑块，两者均保留正文全宽。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/main.rs)

- `ui.minecraft_main(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `scrollbar_placement` | 属性 | `MinecraftScrollbarPlacement` | Reserved |
| `offsets` | 属性 | `MinecraftLayoutOffsets` | 四边为 0 |
| `gap` | 属性 | `f32` | 0 |
| `scroll_height` | 属性 | `f32` | 跟随布局 |
| `bind_scroll_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_main("viewport")
    .height(320.0)
    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
    .gap(8.0)
    .content(|ui| { ui.minecraft_text("seed").text("World seed"); });
```

</details>

<a id="api-MinecraftContainer"></a>
<details>
<summary><strong>容器 · MinecraftContainer</strong></summary>

提供带内边距的内容区域，并根据窗口宽度调整尺寸。 fluid 让内容填满可用宽度。使用适应性宽度时，viewport_width 用于计算对应断点的容器尺寸。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/container.rs)

- `ui.minecraft_container(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `fluid` | 属性 | `bool` | false |
| `viewport_width` | 属性 | `impl Into<Binding<f32>>` | 未指定 |
| `gap` | 属性 | `f32` | 0 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_container("layout")
    .fluid(true)
    .gap(8.0)
    .content(|ui| { ui.minecraft_text("world").text("Forest"); });
```

</details>

<a id="api-MinecraftRow"></a>
<details>
<summary><strong>栅格行 · MinecraftRow</strong></summary>

按响应式 12 栅格单位排列子列。 用 col 声明各子列。dense 或 no_gutters 调整列间距，justify 分配剩余空间。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/row.rs)

- `ui.minecraft_row(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `dense` | 属性 | `bool` | false |
| `no_gutters` | 属性 | `bool` | false |
| `viewport_width` | 属性 | `impl Into<Binding<f32>>` | 未指定 |
| `available_width` | 属性 | `impl Into<Binding<f32>>` | 未指定 |
| `justify` | 属性 | `MinecraftGridJustify` | Start |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `justify_at` | 属性 | `breakpoint: MinecraftGridBreakpoint, justify: MinecraftGridJustify` | 未指定 |
| `col` | 插槽 | `id: impl Into<String>, column: MinecraftCol, compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_row("world_grid")
    .no_gutters(true)
    .col("forest", MinecraftCol::new().cols(6), |ui| {
        ui.minecraft_text("name").text("Forest");
    })
    .col("desert", MinecraftCol::new().cols(6), |ui| {
        ui.minecraft_text("name").text("Desert");
    });
```

</details>

<a id="api-MinecraftCol"></a>
<details>
<summary><strong>栅格列 · MinecraftCol</strong></summary>

针对不同窗口宽度设置列宽、偏移和顺序。 cols 设置默认跨度。cols_at、offset_at 和 order_at 用于按断点覆盖默认行为。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/column.rs)

- `ui.minecraft_col(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `cols` | 属性 | `u8` | 均分 |
| `offset` | 属性 | `u8` | 0 |
| `order` | 属性 | `i8` | 0 |
| `gap` | 属性 | `f32` | 0 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `cols_at` | 属性 | `breakpoint: MinecraftGridBreakpoint, cols: u8` | 未指定 |
| `equal_width_at` | 属性 | `breakpoint: MinecraftGridBreakpoint` | 未指定 |
| `offset_at` | 属性 | `breakpoint: MinecraftGridBreakpoint, cols: u8` | 未指定 |
| `order_at` | 属性 | `breakpoint: MinecraftGridBreakpoint, order: i8` | 未指定 |

```rust
let col = MinecraftCol::new()
    .cols(12)
    .cols_at(MinecraftGridBreakpoint::Sm, 6);
ui.minecraft_row("grid").col("responsive", col, |ui| {
    ui.minecraft_text("value").text("Half width on larger screens");
});
```

</details>

<a id="api-MinecraftSpacer"></a>
<details>
<summary><strong>留白 · MinecraftSpacer</strong></summary>

在相邻控件之间保留指定的空白区域。 height 设置留白区的高度。需要放入子控件时，使用 content 和 gap。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/spacer.rs)

- `ui.minecraft_spacer(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `gap` | 属性 | `f32` | 0 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_text("upper").text("General");
ui.minecraft_spacer("space").height(24.0);
ui.minecraft_text("lower").text("Advanced");
```

</details>

<a id="api-MinecraftPanel"></a>
<details>
<summary><strong>面板 · MinecraftPanel</strong></summary>

将设置、内容和操作组合到带边框的 Ore UI 区域。 设置 title 和 subtitle，或自定义 header。actions、content 和 footer 分别用于操作、正文和页脚，body_height 使正文可以独立滚动。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/panel.rs)

- `ui.minecraft_panel(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `subtitle` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `actions_width` | 属性 | `f32` | 未指定 |
| `gap` | 属性 | `f32` | 0 |
| `body_height` | 属性 | `f32` | 未指定 |
| `header` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `actions` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `footer` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.column("summary").gap(0.0).content(|ui| {
    ui.minecraft_panel("mode")
        .content(|ui| { ui.minecraft_text("value").text("Survival"); });
    ui.minecraft_panel("difficulty")
        .content(|ui| { ui.minecraft_text("value").text("Normal"); });
});

// 面板贴合其他区域时也保留独立边框。
ui.minecraft_panel("settings")
    .border_collapse(BorderCollapse::Separate)
    .title("World settings")
    .subtitle("Local world")
    .content(|ui| { ui.minecraft_text("seed").text("Seed: 42"); });
```

</details>

<a id="api-MinecraftAppbar"></a>
<details>
<summary><strong>应用栏 · MinecraftAppbar</strong></summary>

在应用顶部或底部展示标题和操作。 leading 在标题前放置操作，left、content 和 right 声明其余插槽。right_width 可取右侧操作宽度之和。position、fixed 和 order 决定在 MinecraftLayout 内的停靠位置和顺序。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/appbar.rs)

- `ui.minecraft_appbar(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `position` | 属性 | `MinecraftAppbarPosition` | Top |
| `fixed` | 属性 | `bool` | true |
| `order` | 属性 | `i32` | 0 |
| `leading_width` | 属性 | `f32` | 未指定 |
| `left_width` | 属性 | `f32` | 未指定 |
| `right_width` | 属性 | `f32` | 未指定 |
| `leading` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `left` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `right` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_appbar("editor")
    .title("Editor")
    .height(48.0)
    .fixed(false)
    .leading(|ui| {
        ui.minecraft_appbar_icon("back").icon("chevron-left").tip("Back");
    })
    .right_width(64.0)
    .right(|ui| {
        ui.minecraft_appbar_button("done").text("Done");
    });
```

</details>

<a id="api-MinecraftAppbarButton"></a>
<details>
<summary><strong>顶栏按钮 · MinecraftAppbarButton</strong></summary>

在顶栏展示带文字标题的紧凑操作，也可附加图标。 设置 text 和可选的 icon、tip 或背景色。icon_size 默认 24。preferred_width() 返回默认宽度，measured_width_at_scale 支持宿主文字度量和字号缩放。content 可自定义内容，on_click 处理操作。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/appbar.rs)

- `ui.minecraft_appbar_button(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `icon` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `color` | 属性 | `impl Into<Binding<u32>>` | 随样式 |
| `tip` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `on_click` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_appbar_button("save")
    .text("Social")
    .icon("friends")
    .icon_size(20.0)
    .tip("Open social features")
    .on_click(|| { /* Save */ });
```

</details>

<a id="api-MinecraftAppbarIcon"></a>
<details>
<summary><strong>顶栏图标按钮 · MinecraftAppbarIcon</strong></summary>

在顶栏展示仅含图标的紧凑操作。 按钮默认以顶栏操作区高度为边长，显式指定 width 可调整按钮宽度。icon 指定资源，icon_size 设置居中图标的边长，默认 24。悬停或键盘聚焦时显示 tip。disabled 控制禁用，on_click 处理激活。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/appbar.rs)

- `ui.minecraft_appbar_icon(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `icon` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `tip` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `on_click` | 事件 | `impl FnMut() + 'static` | 无回调 |

```rust
ui.minecraft_appbar_icon("menu")
    .icon("menu")
    .icon_size(24.0)
    .tip("Open navigation")
    .on_click(|| { /* Toggle navigation */ });
```

</details>

<a id="api-MinecraftHeader"></a>
<details>
<summary><strong>标题栏 · MinecraftHeader</strong></summary>

居中排列标题，并为左右两侧保留尺寸一致的操作区域。 side_width 为左右两侧预留等宽空间。title_content 自定义标题，title 用于纯文字标题。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/header.rs)

- `ui.minecraft_header(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `side_width` | 属性 | `f32` | 未指定 |
| `title_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `left` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `right` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_header("world_header")
    .title("World settings")
    .side_width(48.0)
    .left(|ui| { ui.minecraft_appbar_icon("back").icon("chevron-left"); });
```

</details>

<a id="api-MinecraftDrawer"></a>
<details>
<summary><strong>抽屉 · MinecraftDrawer</strong></summary>

在内容旁边或上方显示侧边区域，支持配置区域尺寸。 mode 可选 Temporary、Persistent、Permanent。collapse_below 设置持久抽屉改用模态的宽度阈值，bind_scroll_offset 保留滚动位置。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/drawer.rs)

- `ui.minecraft_drawer(id: impl Into<String>, open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `close_label` | 属性 | `impl Into<Binding<String>>` | × |
| `drawer_size` | 属性 | `f32` | 320 |
| `location` | 属性 | `MinecraftOverlayLocation` | Start |
| `mode` | 属性 | `MinecraftDrawerMode` | Temporary |
| `collapse_below` | 属性 | `f32` | 760 |
| `close_on_overlay` | 属性 | `bool` | true |
| `close_on_escape` | 属性 | `bool` | true |
| `bind_scroll_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `base` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `header` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `footer` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_drawer("nav", Signal::new(false), (700.0, 500.0))
    .mode(MinecraftDrawerMode::Temporary)
    .location(MinecraftOverlayLocation::Start)
    .drawer_size(240.0)
    .content(|ui| { ui.minecraft_text("nav_title").text("Worlds"); });
```

</details>

<a id="api-MinecraftScrollView"></a>
<details>
<summary><strong>滚动视图 · MinecraftScrollView</strong></summary>

在指定高度内滚动静态文本或可交互控件。 height 定义视口。height(Length::Auto) 配合 max_height 可让短内容按需收缩。items 放置文本，content 放置交互控件。默认透明无框，frame(true) 开启外框。scrollbar 默认 Auto，滚动时显示、空闲后淡出。Always 常驻，Hidden 隐藏滚动条并保留滚动操作。scrollbar_placement 默认 Reserved，右侧预留滚动槽。Overlay 覆盖显示细滑块，OverlayWithTrack 覆盖显示完整轨道和立体滑块，两者均保留正文全宽。bind_offset 可读取或重设滚动位置。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/scroll_view.rs)

- `ui.minecraft_scroll_view(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `gap` | 属性 | `gap: f32` | 0 |
| `content` | 插槽 | `compose: impl FnOnce(&mut Ui)` | 未设置 |
| `scrollbar` | 属性 | `MinecraftScrollbarMode` | Auto |
| `scrollbar_placement` | 属性 | `MinecraftScrollbarPlacement` | Reserved |
| `items` | 属性 | `Vec<Binding<String>>` | 空 |
| `font_size` | 属性 | `f32` | 15 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `bind_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `frame` | 属性 | `bool` | false |

```rust
ui.minecraft_scroll_view("scroll")
    .height(Length::Auto)
    .max_height(320.0)
    .scrollbar(MinecraftScrollbarMode::Auto)
    .scrollbar_placement(MinecraftScrollbarPlacement::OverlayWithTrack)
    .gap(6.0)
    .content(|ui| {
        ui.minecraft_text_field("name").placeholder("World name");
        for index in 0..12 {
            ui.minecraft_text(index.to_string()).text(format!("Row {index}"));
        }
    });
```

</details>

<a id="api-MinecraftVirtualScroll"></a>
<details>
<summary><strong>虚拟滚动 · MinecraftVirtualScroll</strong></summary>

长列表仅挂载可见及临近条目。 构造时传入总条数、固定行高和行声明，通过 height 或 size 设置视口。overscan 预留附近条目，item_key 提供稳定 ID。scrollbar 默认 Auto，空闲后自动淡出。scrollbar_placement 默认 Reserved，右侧预留滚动槽。Overlay 覆盖显示细滑块，OverlayWithTrack 覆盖显示完整轨道和立体滑块，两者均保留整行宽度。 [查看展示源码](apps/gallery/ui/src/showcase/pages/layout/scroll_view.rs)

- `ui.minecraft_virtual_scroll(id: impl Into<String>, item_count: impl Into<Binding<usize>>, item_height: f32, row: impl Fn(usize) -> Node + 'static)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `scrollbar` | 属性 | `MinecraftScrollbarMode` | Auto |
| `scrollbar_placement` | 属性 | `MinecraftScrollbarPlacement` | Reserved |
| `overscan` | 属性 | `usize` | 4 |
| `item_key` | 属性 | `impl Fn(usize) -> String + 'static` | 行索引 |
| `bind_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |

```rust
ui.minecraft_virtual_scroll("seed_rows", 1_000, 32.0, |index| {
    Node::component(
        index.to_string(), Layout::default(),
        MinecraftText::new(format!("Seed {index}")),
    )
})
.height(340.0)
.scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
.overscan(4);
```

</details>

<a id="group-data"></a>

### 数据展示

<a id="api-MinecraftTable"></a>
<details>
<summary><strong>表格 · MinecraftTable</strong></summary>

用独立的表头、表体和表尾呈现静态结构化数据。 用 header_rows 设置表头，并为每行指定稳定 ID。column_widths 设置列宽，striped 或 hover 提升行的辨识度。 [查看展示源码](apps/gallery/ui/src/showcase/pages/data/table.rs)

- `ui.minecraft_table(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `caption` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `hover` | 属性 | `bool` | false |
| `striped` | 属性 | `bool` | false |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `column_widths` | 属性 | `Vec<Option<f32>>` | 空 |
| `row_height` | 属性 | `f32` | 40 |
| `header_rows` | 属性 | `Vec<MinecraftTableRow>` | 空 |
| `rows` | 属性 | `Vec<MinecraftTableRow>` | 空 |
| `footer_rows` | 属性 | `Vec<MinecraftTableRow>` | 空 |

```rust
ui.minecraft_table("resources")
    .header_rows(vec![MinecraftTableRow::new(
        "head", vec![MinecraftTableCell::text("Biome")],
    )])
    .rows(vec![MinecraftTableRow::new(
        "forest", vec![MinecraftTableCell::text("Forest")],
    )])
    .striped(true);
```

</details>

<a id="api-MinecraftDataTable"></a>
<details>
<summary><strong>数据表格 · MinecraftDataTable</strong></summary>

在表格上提供排序、筛选、分页和行选择。 rows 接收固定列表或响应式快照。bind_options 共享排序和分页选项。Server 模式传入当前页和总数量 items_length。loading_height 用像素或行数指定占位高度。 [查看展示源码](apps/gallery/ui/src/showcase/pages/data/data_table.rs)

- `ui.minecraft_data_table(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `columns` | 属性 | `Vec<MinecraftDataColumn>` | 空 |
| `rows` | 属性 | `impl Into<Binding<Rc<[MinecraftDataRow]>>>` | 未指定 |
| `mode` | 属性 | `MinecraftDataTableMode` | Client |
| `items_length` | 属性 | `impl Into<Binding<usize>>` | 0 |
| `bind_options` | 绑定 | `Signal<MinecraftDataTableOptions>` | 内部状态 |
| `items_per_page_options` | 属性 | `Vec<usize>` | 10 / 25 / 50 / 100 |
| `bind_selection` | 绑定 | `Signal<Vec<String>>` | 内部状态 |
| `show_select` | 属性 | `bool` | false |
| `multi_sort` | 属性 | `bool` | false |
| `loading` | 属性 | `impl Into<Binding<bool>>` | false |
| `loading_auto_height` | 属性 | `bool` | true |
| `loading_height` | 属性 | `MinecraftDataLoadingHeight` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `no_data_text` | 属性 | `impl Into<Binding<String>>` | No data |
| `loading_text` | 属性 | `impl Into<Binding<String>>` | Loading… |
| `items_per_page_text` | 属性 | `impl Into<Binding<String>>` | Items per page |
| `on_options_change` | 事件 | `impl FnMut(ValueChange<MinecraftDataTableOptions>) + 'static` | 无回调 |
| `on_selection_change` | 事件 | `impl FnMut(ValueChange<Vec<String>>) + 'static` | 无回调 |
| `no_data_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `loading_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_data_table("inventory")
    .columns(vec![MinecraftDataColumn::new("name", "Item")])
    .rows(vec![MinecraftDataRow::new("oak").cell("name", "Oak")])
    .show_select(true);
```

</details>

<a id="api-MinecraftAvatar"></a>
<details>
<summary><strong>头像 · MinecraftAvatar</strong></summary>

使用首字母、图标或传入的图片标识玩家。 variant 选择表面样式，size 设置头像宽高，rounded 设置圆角。icon_size 约束占位图标边长，默认 24。Elevated 支持外投影。 [查看展示源码](apps/gallery/ui/src/showcase/pages/data/avatar.rs)

- `ui.minecraft_avatar(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `variant` | 属性 | `MinecraftAvatarVariant` | Elevated |
| `color` | 属性 | `impl Into<Binding<u32>>` | 0xff242425 |
| `rounded` | 属性 | `f32` | 0 |
| `elevation` | 属性 | `u8` | 0 |
| `src` | 属性 | `&'static [u8]` | 未指定 |
| `icon` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `alt` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `on_click` | 事件 | `impl FnMut() + 'static` | 无回调 |

```rust
ui.minecraft_avatar("profile")
    .text("MC")
    .icon("players")
    .icon_size(32.0)
    .variant(MinecraftAvatarVariant::Outlined)
    .size(MinecraftAvatarSize::Large);
```

</details>

<a id="api-MinecraftBadge"></a>
<details>
<summary><strong>徽标 · MinecraftBadge</strong></summary>

在邻近内容旁显示数量、短状态或圆点。 anchor 设置相邻标签。dot 使用圆点代替数字，inline 让徽标与标签同行显示。 [查看展示源码](apps/gallery/ui/src/showcase/pages/data/badge.rs)

- `ui.minecraft_badge(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 11 |
| `color` | 属性 | `u32` | 随样式 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `anchor` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `dot` | 属性 | `bool` | false |
| `inline` | 属性 | `bool` | false |
| `elevation` | 属性 | `u8` | 0 |
| `anchor_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_badge("invites")
    .text("3")
    .anchor("Invites")
    .inline(true);
```

</details>

<a id="api-MinecraftChip"></a>
<details>
<summary><strong>标签块 · MinecraftChip</strong></summary>

表示可选中或移除的短标签和筛选条件。 用 selected 绑定选中状态。标签可移除时启用 closable，并用 on_close 从数据中移除标签。 [查看展示源码](apps/gallery/ui/src/showcase/pages/data/chip.rs)

- `ui.minecraft_chip(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 14 |
| `color` | 属性 | `u32` | 随样式 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `selected` | 属性 | `impl Into<Binding<bool>>` | false |
| `closable` | 属性 | `bool` | false |
| `on_click` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |

```rust
ui.minecraft_chip("biome")
    .text("Forest")
    .selected(true)
    .closable(true);
```

</details>

<a id="api-MinecraftSkinViewer"></a>
<details>
<summary><strong>皮肤查看器 · MinecraftSkinViewer</strong></summary>

以三维方式预览 Minecraft 玩家皮肤，支持拖动旋转和姿势动画。 MinecraftSkinTexture::from_rgba 接收 64×64、64×32 或 128×128 皮肤数据。slim 和 show_second_layer 控制模型，scale 设置缩放，pose 和 auto_rotate 控制动画。background 设置底色，默认透明。开启 transparent_background 后透出父布局，关闭后恢复设定的底色。拖动后 on_view_change 以角度报告偏航和俯仰。 [查看展示源码](apps/gallery/ui/src/showcase/pages/data/skin_viewer.rs)

- `ui.minecraft_skin_viewer(id: impl Into<String>, skin: impl Into<Binding<MinecraftSkinTexture>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `skin` | 属性 | `impl Into<Binding<MinecraftSkinTexture>>` | 构造时指定 |
| `slim` | 属性 | `impl Into<Binding<bool>>` | false |
| `scale` | 属性 | `f32` | 6 |
| `show_second_layer` | 属性 | `impl Into<Binding<bool>>` | true |
| `pose` | 属性 | `MinecraftSkinPose` | Idle |
| `auto_rotate` | 属性 | `impl Into<Binding<bool>>` | true |
| `pitch` | 属性 | `f32` | -12 |
| `yaw` | 属性 | `f32` | -20 |
| `interactive` | 属性 | `impl Into<Binding<bool>>` | true |
| `background` | 属性 | `impl Into<Binding<u32>>` | 透明 |
| `transparent_background` | 属性 | `impl Into<Binding<bool>>` | false |
| `on_view_change` | 事件 | `impl FnMut((f32, f32)) + 'static` | 无回调 |

```rust
let skin = MinecraftSkinTexture::sample();
let transparent = Signal::new(false);
let checked = transparent.clone();
ui.minecraft_skin_viewer("player", skin)
    .scale(6.0)
    .pose(MinecraftSkinPose::None)
    .auto_rotate(false)
    .background(0xff252b37)
    .transparent_background(Binding::from_reader(move || checked.get()))
    .interactive(true);
ui.minecraft_checkbox("transparent_background")
    .text("透明背景")
    .bind_checked(transparent);
```

</details>

<a id="group-overlays"></a>

### 浮层与对话框

<a id="api-MinecraftOverlay"></a>
<details>
<summary><strong>浮层 · MinecraftOverlay</strong></summary>

在当前界面上方显示浮动区域，同时可添加遮罩。 传入打开状态信号和视口尺寸。modal 控制是否拦截背景输入，location 设置浮层位置。 [查看展示源码](apps/gallery/ui/src/showcase/pages/overlays/overlay.rs)

- `ui.minecraft_overlay(id: impl Into<String>, open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `location` | 属性 | `MinecraftOverlayLocation` | Center |
| `scrim` | 属性 | `u32` | 0x99000000 |
| `modal` | 属性 | `bool` | true |
| `close_on_overlay` | 属性 | `bool` | true |
| `close_on_escape` | 属性 | `bool` | true |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `base` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `surface_size` | 属性 | `width: f32, height: f32` | 480 × 360 |

```rust
let open = Signal::new(false);
ui.minecraft_overlay("preview", open, (700.0, 500.0))
    .surface_size(320.0, 180.0)
    .modal(true)
    .content(|ui| { ui.minecraft_text("message").text("World preview"); });
```

</details>

<a id="api-MinecraftDialog"></a>
<details>
<summary><strong>对话框 · MinecraftDialog</strong></summary>

用模态界面显示提示或承载简短任务。 surface_size 设置面板首选宽高，实际尺寸受视口限制。标题和正文支持换行。scroll_mode 默认 Auto，正文独立滚动，可用 bind_body_offset 绑定位置。嵌套布局可设为 Disabled，让高度为 Length::Fill 的子布局分配空间。示例用侧栏切换通用和音频，在通用页顶部用 MinecraftButtonTabs 切换世界和显示，子页正文使用无框布局。body_padding 和 body_gap 调整内容间距，footer_bevel 和 footer_divider 控制底部样式。actions 的直接子按钮根据宽度和字号排列，stack_actions 可强制纵排或横排。用关闭句柄结束对话框。persistent 阻止点击遮罩或按 Escape 关闭。 [查看展示源码](apps/gallery/ui/src/showcase/pages/overlays/dialog.rs)

- `ui.minecraft_dialog(id: impl Into<String>, open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `scroll_mode` | 属性 | `MinecraftDialogScrollMode` | Auto |
| `stack_actions` | 属性 | `impl Into<Binding<bool>>` | 按可用宽度自动排列 |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `show_close` | 属性 | `impl Into<Binding<bool>>` | true |
| `persistent` | 属性 | `bool` | false |
| `close_on_overlay` | 属性 | `bool` | true |
| `close_on_escape` | 属性 | `bool` | true |
| `body_padding` | 属性 | `Insets` | 16 |
| `body_gap` | 属性 | `f32` | 6 |
| `bind_body_offset` | 绑定 | `Signal<f32>` | 内部状态 |
| `action_height` | 属性 | `f32` | 72 |
| `action_padding` | 属性 | `Insets` | 16 |
| `footer_divider` | 属性 | `bool` | false |
| `footer_bevel` | 属性 | `bool` | false |
| `elevation` | 属性 | `u8` | 0 |
| `on_dismiss` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `title_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `base` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `surface_size` | 属性 | `width: f32, height: f32` | 520 × 320 |
| `actions` | 插槽 | `compose: impl Fn(MinecraftDialogActions, &mut Ui) + 'static` | 未设置 |

```rust
let open = Signal::new(true);
let viewport = (700.0_f32, 500.0_f32);
let page = Signal::new("general".to_owned());
let tab = Signal::new("world".to_owned());
let name = Signal::new("Overworld".to_owned());
let particles = Signal::new(true);
let volume = Signal::new(50_u8);
let world_offset = Signal::new(0.0);
let display_offset = Signal::new(0.0);
let audio_offset = Signal::new(0.0);
ui.minecraft_dialog("settings", open, viewport)
    .title("Settings")
    .surface_size(640.0, 460.0)
    .border_collapse(BorderCollapse::Auto)
    .scroll_mode(MinecraftDialogScrollMode::Disabled)
    .body_padding(0.0.into())
    .footer_bevel(true)
    .content(move |ui| {
        ui.row("pages").height(Length::Fill).content(|ui| {
            ui.minecraft_sidebar("navigation")
                .width(Length::Auto)
                .max_width(156.0)
                .height(Length::Fill)
                .compact(viewport.0 - 24.0 < 480.0)
                .items(vec![
                    MinecraftListItem::new("general", "General")
                        .icon(MinecraftIconSet::Normal, "settings"),
                    MinecraftListItem::new("audio", "Audio")
                        .icon(MinecraftIconSet::Color, "sound-block"),
                ])
                .selection_style(MinecraftListSelectionStyle::LeadingAccent)
                .bind_selection(page.clone());
            if page.get() == "audio" {
                let volume = volume.clone();
                ui.minecraft_main("audio")
                    .height(Length::Fill)
                    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                    .bind_scroll_offset(audio_offset.clone())
                    .content(move |ui| {
                        ui.minecraft_slider("volume").bind_value(volume.clone());
                    });
                return;
            }
            let (name, particles) = (name.clone(), particles.clone());
            let offsets = (world_offset.clone(), display_offset.clone());
            ui.minecraft_button_tabs("general")
                .height(Length::Fill)
                .padding(12.0)
                .items(vec![
                    MinecraftTabItem::new("world", "World"),
                    MinecraftTabItem::new("display", "Display"),
                ])
                .bind_selection(tab.clone())
                .content(move |key, ui| {
                    let world = key == "world";
                    let offset = if world { &offsets.0 } else { &offsets.1 };
                    let (name, particles) = (name.clone(), particles.clone());
                    ui.minecraft_main(key)
                        .height(Length::Fill)
                        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                        .bind_scroll_offset(offset.clone())
                        .content(move |ui| {
                            if world {
                                ui.minecraft_text_field("name").bind_text(name.clone());
                            } else {
                                ui.minecraft_switch("particles")
                                    .text("Particles")
                                    .bind_checked(particles.clone());
                            }
                        });
                });
        });
    })
    .actions(|dialog, ui| {
        ui.minecraft_button("done").text("Done").on_activate(move |_| {
            dialog.close();
        });
    });
```

</details>

<a id="api-MinecraftConfirm"></a>
<details>
<summary><strong>确认对话框 · MinecraftConfirm</strong></summary>

在执行操作前要求用户明确确认。 取消和确认按钮按文案宽度自动排列，stack_actions(true) 强制纵排，false 强制横排。danger 突出危险操作，on_confirm 和 on_cancel 分别处理结果。 [查看展示源码](apps/gallery/ui/src/showcase/pages/overlays/confirm.rs)

- `ui.minecraft_confirm(id: impl Into<String>, open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `confirm_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `cancel_text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `danger` | 属性 | `impl Into<Binding<bool>>` | false |
| `show_close` | 属性 | `impl Into<Binding<bool>>` | false |
| `stack_actions` | 属性 | `impl Into<Binding<bool>>` | 按可用宽度自动排列 |
| `elevation` | 属性 | `u8` | 0 |
| `on_confirm` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `on_cancel` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `base` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `surface_size` | 属性 | `width: f32, height: f32` | 未指定 |

```rust
ui.minecraft_confirm("delete", Signal::new(false), (700.0, 500.0))
    .title("Delete world?")
    .confirm_text("Delete")
    .danger(true)
    .on_confirm(|| { /* Delete world */ });
```

</details>

<a id="api-MinecraftMenu"></a>
<details>
<summary><strong>菜单 · MinecraftMenu</strong></summary>

在触发控件旁打开与当前场景相关的操作列表。 构造时绑定打开状态，items 声明操作。为 MinecraftMenuItem 添加 icon，icon_size 可在菜单或单项设置，默认 24。menu_width 和 location 控制菜单宽度和位置。 [查看展示源码](apps/gallery/ui/src/showcase/pages/overlays/menu.rs)

- `ui.minecraft_menu(id: impl Into<String>, open: Signal<bool>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `icon_size` | 属性 | `f32` | 24 |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `item` | 属性 | `MinecraftMenuItem` | 未指定 |
| `items` | 属性 | `Vec<MinecraftMenuItem>` | 空 |
| `location` | 属性 | `FloatingPosition` | 底部起点，间隔 6 |
| `elevation` | 属性 | `u8` | 0 |
| `close_on_content_click` | 属性 | `bool` | true |
| `menu_width` | 属性 | `width: f32` | 180 |
| `trigger_content` | 插槽 | `compose: impl Fn(&mut Ui, Signal<bool>) + 'static` | 未设置 |

```rust
ui.minecraft_menu("world_actions", Signal::new(false))
    .label("More actions")
    .icon_size(20.0)
    .items(vec![MinecraftMenuItem::new("Open world").icon("mc-world")])
    .close_on_content_click(true);
```

</details>

<a id="api-MinecraftTooltip"></a>
<details>
<summary><strong>悬停提示 · MinecraftTooltip</strong></summary>

在鼠标悬停或键盘聚焦时，在目标附近显示简短说明。 trigger_content 声明目标，popup_content 可替换提示正文。placement 设置首选方向，delay 使用毫秒。 [查看展示源码](apps/gallery/ui/src/showcase/pages/overlays/tooltip.rs)

- `ui.minecraft_tooltip(id: impl Into<String>, content: impl Into<Binding<String>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `disabled` | 属性 | `impl Into<Binding<bool>>` | false |
| `placement` | 属性 | `MinecraftTooltipPlacement` | Top |
| `delay` | 属性 | `u64` | 0 |
| `elevation` | 属性 | `u8` | 0 |
| `trigger_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `popup_content` | 插槽 | `width: f32, compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_tooltip("seed_help", "Copy the world seed")
    .placement(MinecraftTooltipPlacement::Top)
    .delay(250)
    .trigger_content(|ui| { ui.minecraft_button("copy").text("Copy"); });
```

</details>

<a id="group-feedback"></a>

### 状态反馈

<a id="api-MinecraftAlert"></a>
<details>
<summary><strong>提示条 · MinecraftAlert</strong></summary>

在页面内显示信息、成功、警告或错误消息。 variant 表示消息类型。closable 添加关闭按钮，点击时调用 on_close。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/alert.rs)

- `ui.minecraft_alert(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `title` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `font_size` | 属性 | `f32` | 16 |
| `variant` | 属性 | `MinecraftAlertVariant` | Info |
| `closable` | 属性 | `impl Into<Binding<bool>>` | false |
| `elevation` | 属性 | `u8` | 0 |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `title_content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.minecraft_alert("backup")
    .title("Backup required")
    .text("Save a copy before changing the world.")
    .variant(MinecraftAlertVariant::Warning)
    .closable(true);
```

</details>

<a id="api-MinecraftSnackbar"></a>
<details>
<summary><strong>临时消息条 · MinecraftSnackbar</strong></summary>

显示短暂的状态消息，可附带撤销等操作。 消息条弹出时播放 toast 音效。timeout 使用毫秒，location 选择顶部或底部。action 添加一个执行回调的按钮。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/snackbar.rs)

- `ui.minecraft_snackbar(id: impl Into<String>, open: Signal<bool>, text: impl Into<Binding<String>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `timeout` | 属性 | `u64` | 4000 ms |
| `location` | 属性 | `MinecraftSnackbarLocation` | Bottom |
| `variant` | 属性 | `MinecraftSnackbarVariant` | Default |
| `elevation` | 属性 | `u8` | 0 |
| `on_close` | 事件 | `impl FnMut() + 'static` | 无回调 |
| `action` | 属性 | `label: impl Into<Binding<String>>, action: impl FnMut() + 'static` | 未指定 |

```rust
ui.minecraft_snackbar("saved", Signal::new(true), "World saved")
    .variant(MinecraftSnackbarVariant::Success)
    .timeout(3000)
    .action("Undo", || { /* Undo change */ });
```

</details>

<a id="api-MinecraftProgress"></a>
<details>
<summary><strong>进度条 · MinecraftProgress</strong></summary>

显示已完成工作的比例，也可表示总量未知的加载状态。 用 value 和 max 表示确定进度，indeterminate 用于总量未知时，show_value 显示数字标签。style 可选 Matrix 立体样式或 Minimal 简约样式，variant 设置状态色，color 可用 ARGB 值覆盖填充色。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/progress.rs)

- `ui.minecraft_progress(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `value` | 属性 | `impl Into<Binding<f32>>` | 0 |
| `max` | 属性 | `f32` | 100 |
| `label` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `show_value` | 属性 | `bool` | true |
| `indeterminate` | 属性 | `impl Into<Binding<bool>>` | false |
| `variant` | 属性 | `MinecraftProgressVariant` | Normal |
| `style` | 属性 | `MinecraftProgressStyle` | Matrix |
| `color` | 属性 | `u32` | 随样式 |

```rust
ui.minecraft_progress("loading")
    .label("Loading world")
    .value(64.0)
    .max(100.0)
    .show_value(true);

ui.minecraft_progress("download")
    .style(MinecraftProgressStyle::Minimal)
    .color(0xff2e6be5)
    .indeterminate(true)
    .show_value(false);
```

</details>

<a id="api-MinecraftSpinner"></a>
<details>
<summary><strong>加载指示器 · MinecraftSpinner</strong></summary>

用小型动画图标表示正在进行的操作。 diameter 默认 48 逻辑像素。深色背景可用 White，浅色背景可用 Black。像素弧每 60 毫秒前进一格，关闭 animated 后停在当前帧。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/spinner.rs)

- `ui.minecraft_spinner(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `diameter` | 属性 | `f32` | 48 |
| `color` | 属性 | `MinecraftSpinnerColor` | White |
| `animated` | 属性 | `impl Into<Binding<bool>>` | true |

```rust
ui.minecraft_spinner("loading")
    .diameter(48.0)
    .color(MinecraftSpinnerColor::Black)
    .animated(true);
```

</details>

<a id="api-MinecraftSkeleton"></a>
<details>
<summary><strong>骨架屏 · MinecraftSkeleton</strong></summary>

数据加载时保留内容占位区域。 height 设置占位高度，通常与待加载内容一致。animated 控制高光是否移动。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/skeleton.rs)

- `ui.minecraft_skeleton(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `animated` | 属性 | `impl Into<Binding<bool>>` | true |

```rust
ui.minecraft_skeleton("title").height(34.0);
ui.minecraft_skeleton("summary")
    .width(210.0)
    .height(18.0);
```

</details>

<a id="api-MinecraftLoadingMask"></a>
<details>
<summary><strong>加载遮罩 · MinecraftLoadingMask</strong></summary>

操作进行期间在当前界面上叠加遮罩，并阻止背景交互。 把开关信号与加载状态绑定。base 声明被覆盖的内容，text 和 animated 配置加载指示。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/loading_mask.rs)

- `ui.minecraft_loading_mask(id: impl Into<String>, open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `text` | 属性 | `impl Into<Binding<String>>` | Loading… |
| `animated` | 属性 | `impl Into<Binding<bool>>` | true |
| `base` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
let loading = Signal::new(true);
ui.minecraft_loading_mask("mask", loading, (700.0, 500.0))
    .text("Loading world")
    .animated(true);
```

</details>

<a id="api-MinecraftPopHost"></a>
<details>
<summary><strong>通知宿主 · MinecraftPopHost</strong></summary>

在界面顶部集中显示通知队列中的消息。 将共享通知队列传给宿主。queue.show 添加消息，弹出时播放 toast 音效。queue.dismiss 可提前关闭。 [查看展示源码](apps/gallery/ui/src/showcase/pages/feedback/pop_host.rs)

- `ui.minecraft_pop_host(id: impl Into<String>, queue: MinecraftPopQueue)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `elevation` | 属性 | `u8` | 0 |
| `surface_width` | 属性 | `width: f32` | 360 |

```rust
let queue = MinecraftPopQueue::default();
ui.minecraft_pop_host("messages", queue.clone())
    .surface_width(300.0);
queue.show("World saved", 2200, MinecraftSnackbarVariant::Success);
```

</details>

<a id="group-configuration"></a>

### 界面配置

<a id="api-MinecraftDefaultsProvider"></a>
<details>
<summary><strong>默认属性 · MinecraftDefaultsProvider</strong></summary>

在子树中为控件提供默认属性，同时允许单个实例显式覆盖。 通过 MinecraftDefaults::with 构造类型化默认属性，仅应用于 content 内声明的后代。 [查看展示源码](apps/gallery/ui/src/showcase/pages/configuration/defaults_provider.rs)

- `ui.minecraft_defaults_provider(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `defaults` | 属性 | `impl Into<Binding<MinecraftDefaults>>` | 未指定 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
let defaults = MinecraftDefaults::default()
    .with::<MinecraftButton, _>(MinecraftButtonDefaults {
        style: Some(MinecraftButtonStyle::Realms),
        font_size: Some(18.0),
    });
ui.minecraft_defaults_provider("defaults").defaults(defaults)
    .content(|ui| { ui.minecraft_button("play").text("Play"); });
```

</details>

<a id="api-MinecraftLocaleProvider"></a>
<details>
<summary><strong>语言配置 · MinecraftLocaleProvider</strong></summary>

为范围内的后代组件提供语言设置和消息目录。 设置 language 与 fallback。catalog 接入共享词典，messages 加入局部文案。right_to_left 提供方向提示。 [查看展示源码](apps/gallery/ui/src/showcase/pages/configuration/locale_provider.rs)

- `ui.minecraft_locale_provider(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `language` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `fallback` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `right_to_left` | 属性 | `impl Into<Binding<bool>>` | false |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |
| `catalog` | 属性 | `catalog: Arc<Catalog>` | 未指定 |
| `messages` | 属性 | `language: impl AsRef<str>, messages: HashMap<String, String>` | 未指定 |

```rust
struct LocalizedTitle;
impl Component for LocalizedTitle {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let locale = cx.inherited::<MinecraftLocaleSettings>();
        let title = locale.as_deref().map_or("Worlds", |l| l.message("worlds"));
        Label::new(title, 18.0, 0xffffffff_u32).into()
    }
}

ui.minecraft_locale_provider("strings")
    .language("zh-hans")
    .fallback("en")
    .messages("en", [("worlds".into(), "Worlds".into())].into())
    .messages("zh-hans", [("worlds".into(), "世界".into())].into())
    .content(|ui| { ui.component("title", LocalizedTitle); });
```

</details>

<a id="api-OreUiTheme"></a>
<details>
<summary><strong>Ore UI 主题 · OreUiTheme</strong></summary>

为子树设置颜色角色，未指定的颜色从上级主题继承。 用 MinecraftThemeColors 覆盖 primary、surface_selected、text_secondary、track、track_fill 和 thumb 等颜色角色。绑定配色可在运行时切换。自定义组件从 ComponentContext 读取合并后的 MinecraftTheme。 [查看展示源码](apps/gallery/ui/src/showcase/pages/configuration/oreui_theme.rs)

- `ui.oreui_theme(id: impl Into<String>)`

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
| `name` | 属性 | `impl Into<Binding<String>>` | 未指定 |
| `colors` | 属性 | `impl Into<Binding<MinecraftThemeColors>>` | 未指定 |
| `content` | 插槽 | `compose: impl Fn(&mut Ui) + 'static` | 未设置 |

```rust
ui.oreui_theme("theme")
    .name("world")
    .colors(MinecraftThemeColors {
        text: Some(0xffb7f3a3),
        text_secondary: Some(0xffaec4ac),
        surface_selected: Some(0xff295a3a),
        track: Some(0xff758e77),
        track_fill: Some(0xff338c50),
        thumb: Some(0xffdefeda),
        ..MinecraftThemeColors::default()
    })
    .content(|ui| { ui.minecraft_text("title").text("Forest"); });
```

</details>

<!-- minecraftui-api:end -->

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

维护控件 API 时，先执行 `cargo doc --locked --no-deps -p minecraftui`，再执行 `node scripts/Generate-Api.mjs`。生成器读取公开签名、Gallery 示例及文案，更新上方接口区块。`--check` 可核对同步结果，`--sync-gallery` 可将新增的构建器属性补入展示页。新控件的默认值需在生成器中核对。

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

项目采用 [MIT 许可证](LICENSE.txt)。字体与图标的随附许可见 [字体目录](assets/fonts/) 和 [图标许可](assets/icons/LICENSE)。

- 感谢 **mcui-oreui** 项目提供 Ore UI 控件样式、状态、图标和 Gallery 展示的参考。来自该项目的图标许可随 [assets/icons/LICENSE](assets/icons/LICENSE) 保留。 [源代码](https://github.com/ShenYuanOR/mcui-oreui) · [组件文档](https://shenyuanor.github.io/mcui-oreui/)
- **CoreUI** 为早期 Ore UI 控件的外观和交互提供参考。 [源代码](https://github.com/Spectrollay-OreUI/CoreUI)
- **Freya** 为组件组合、基础元素分层和响应式更新提供架构参考。 [源代码](https://github.com/freya-rs/freya)
