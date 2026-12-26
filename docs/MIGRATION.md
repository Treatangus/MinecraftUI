# 升级到 MinecraftUI 1.1

## 从 1.0 升级

统一更新本地 `minecraftui` 及直接依赖的工作区包至 `1.1.0`。现有普通控件、`ui.view`、默认渲染模式和应用 ID 保持原用法。更新 Android 宿主时同步替换框架的 Kotlin 文件和 Rust 桥接库，新增的表面生命周期方法需要两端匹配。

| 原有做法 | 1.1 可选写法 | 适用场景 |
| --- | --- | --- |
| 用 `Signal<Page>` 和多个来源字段记录上页 | `ui.navigation(root, ...)` 或 `ui.navigation_with(&nav, ...)` | 多层详情、返回、每次访问拥有独立状态 |
| 读取整个模型再取一个字段 | `model.with(...)` 或 `model.select(...)` | 前者按引用读取，后者只在所选值变化时通知下游 |
| 每次执行依赖多个信号的计算 | `Binding::distinct(...)` | 对输出做相等比较，保留动态依赖 |
| 父级刷新时重新执行子视图闭包 | `ui.view_with(props, render)` | 输入可比较，绘制函数不捕获环境 |
| 手写命中和帧日志 | 启用 `inspector` 并安装 [Inspector](../include/examples/inspector.rs) | 开发期在应用内定位布局和事件目标 |

[导航示例](../include/examples/navigation.rs) 将枚举作为路由。`push` 忽略连续相同的目标和参数，`pop` 到达根页时返回 `false`，`replace` 重建栈顶，`reset` 重建整个栈。使用 `ui.saveable` 保存需要在返回时取回的值。普通 `ui.state` 随页面卸载，返回后重新初始化。

临时展开的内容可以在 `ui.row()`、`ui.column()` 或 `ui.stack()` 上使用 `.on_back(move || expanded.set(false))`。回调返回 `true` 会消费这次返回，返回 `false` 时交给下一个可处理的容器或页面。只在面板展开时注册，见 [Gallery 侧栏](../apps/gallery/ui/src/showcase/sidebar.rs)。原有 `Application::on_back` 仍作为窗口最终的处理入口。

进程恢复由宿主主动接入。`Navigator::snapshot` 的回调把路由转为稳定字符串，恢复时由 `Navigator::restore` 或 `restore_history` 反向解析。每个编码最多 1024 字节，整份历史最多 64 项且不超过 128 KiB。编码或校验失败时由应用回到已知入口。Gallery 可读取 1.0 的单页记录，历史省略时仍保留可恢复的当前页。若外部代码使用 `GalleryNavigation` 结构体字面量，新增 `history: None` 。

Android 的标准启动沿用原生缓冲。自有宿主如需试用交换链，可覆盖 `MinecraftActivity.useVulkanSwapchain()` 并返回 `true`。能力与降级判断见[真机验证](VERIFICATION.md)。设置保留在应用层。

## 从 0.4 升级时的 API 变化

1.0 含破坏性 API 变更。先在业务项目中保存一份可恢复的副本，再将直接使用的框架包切换到同一份 1.0 源码。依赖配置见[快速开始](../README.md#快速开始)，可运行的桌面示例见[创建桌面窗口](component-architecture.md#创建桌面窗口)。

## 仍使用 0.3 的项目

迁移程序只识别 0.4 的已知调用。若项目仍有 0.3 写法，先识别下表中的人工迁移项。可以直接采用 1.0 写法，跳过已经失效的过渡接口。

| 旧代码特征 | 1.0 处理方式 |
| --- | --- |
| `ui.minecraft_button("save")` 和单独的标题 | 将文案传入 `ui.button("保存")`。定位标签、业务键和控件文案分开处理。 |
| 旧选择器或自动补全构造器接收 ID 和选择值 | 将真实选择和数据来源交给对应控件的绑定属性。不要删除选项值、路由和资源键。 |
| `ui.minecraft_row` 与 `ui.minecraft_col` 曾表示栅格 | 栅格使用 `grid_row` 与 `grid_column`，普通行列继续使用 `row` 与 `column`。 |
| `OreUiSize`、`MinecraftDefaults` 或 `Dimens` | 使用控件默认值或应用自己的命名常量。旧尺寸需要逐项核对，旧款中号按钮为 200 × 40 逻辑像素。 |
| `on_click`、旧的左右附加内容 | 动作使用 `on_activate`。自定义布局可以直接组合原生行、列、图标及按钮。 |
| 旧 Android 工程自行轮询 JNI 音效、使用 SoundPool | 新宿主负责播放与暂停。切换后移除旧的重复播放与打包路径，保留应用自有声音。 |

## 检查和转换 0.4 源码

在 MinecraftUI 仓库根目录执行下列命令。先保存业务项目的工作副本，将 `../MyApp/src` 换成纯旧版 Rust 源文件或目录。第一次只统计和定位，第二次按已确认的旧版语法写入。混有新旧调用的文件请逐项检查。

```powershell
cargo run --locked -p minecraftui-migrate -- --check --from-0.4 ../MyApp/src
cargo run --locked -p minecraftui-migrate -- --apply --from-0.4 --test-tags ../MyApp/src
cargo fmt --manifest-path ../MyApp/Cargo.toml
cargo test --manifest-path ../MyApp/Cargo.toml
```

- 省略 `--test-tags` 会移除可以安全舍弃的旧定位 ID。保留该选项会把可转写的旧 ID 放入 `.test_tag(...)`，方便调整自动化测试。
- `--check` 不写文件，报告可转换数量和需复核的位置。它不是一个要求零命中的 CI 门禁。`--apply` 必须与 `--from-0.4` 一起使用，**只对原始旧代码运行一次**。例如两代 `ui.text("…")` 的单参数可能分别代表 ID 和内容。
- 工具按 Rust 语法树定位已识别的构建器、导入和作用域。宏展开、自有包装、类型推断才能区分的同名方法、带副作用的参数顺序、跨语句拼接的构建器都需人工复核。先读差异，再编译并回归业务交互。不要对整个仓库做字符串替换。
- [完整旧版样例](../tools/migrate/tests/fixtures/gallery-v04.rs.txt) 和 [独立使用方检查](../scripts/Test-Consumer.ps1) 覆盖只读检查、改写、编译、挂载、列表业务值和事件。

## 从标识符转向业务参数

同一画面中的静态控件通常由调用位置区分。文案直接传给构造器。数据重排时由调用者给出稳定业务键，测试定位单独设置。

**之前**

```text
ui.column("panel").content(|ui| {
    ui.text("heading").text("World settings");
    ui.switch("notifications").text("Notifications").bind_checked(enabled);
    ui.button("save").text("Save").style(MinecraftButtonStyle::Green);
    ui.list("worlds")
        .items(vec![MinecraftListItem::new("world-17", "Forest")])
        .bind_single(selected);
});
```

**现在**

```rust
use minecraftui::{prelude::*, MinecraftButtonVariant, MinecraftListItem};

let mut ui = Ui::new();
let enabled = Signal::new(true);
let selected = Signal::new("world-17".to_owned());
ui.column().content(|ui| {
    ui.text("World settings");
    ui.switch().text("Notifications").bind_checked(&enabled);
    ui.button("Save")
        .variant(MinecraftButtonVariant::Primary)
        .test_tag("save");
    ui.list()
        .items(vec![MinecraftListItem::new("world-17", "Forest")])
        .bind_selection(selected.clone());
});
let mut scene = ui.mount();
scene.layout(Bounds { width: 420., height: 480., ..Default::default() });
assert!(scene.semantics().iter().any(|n| n.label == "Forest" && n.checked == Some(true)));
assert_eq!(selected.peek(), "world-17");
```

`world-17` 是选项值，必须保留。从循环构造动态子树时，给 `ui.key(...)` 或 `ui.items_by_key(...)` 传记录 ID，避免使用下标或本地化标题。`test_tag` 不参与状态匹配。

## 显式区分初值、受控输入和双向绑定

之前把初值与页面状态都装进临时 `Signal::new(...)`，很难看出哪些值需要跨重建保留。现在先选所有者。给默认值时由控件管理，读写共享偏好时使用绑定，需要校验的写入由受控回调决定。

```rust
use minecraftui::prelude::*;

let mut ui = Ui::new();
let music = ui.state(true);
let allow = Signal::new(false);
let edited = allow.clone();
ui.switch().text("自动更新").default_checked(true);
ui.switch().text("音乐").bind_checked(&music);
ui.switch().text("仅允许开启").checked(&allow).on_change(move |event| {
    if event.new_value {
        edited.set(true);
    }
});
let mut scene = ui.mount();
scene.layout(Bounds { width: 360., height: 320., ..Default::default() });
let enable = scene.semantics().into_iter().find(|n| n.label == "仅允许开启").unwrap();
assert!(scene.activate_semantic(&enable.path));
assert!(allow.peek());
assert!(scene.activate_semantic(&enable.path));
assert!(allow.peek());
```

业务操作使用 `.on_activate(move |event| …)`，只关心动作时用 `move |_| …`。变更事件读取 `old_value`、`new_value`。已有双向绑定时，监听器负责额外业务动作，避免再手动反转一次。联动数字输入可用 `IntField` 管理编辑中的文本与有效值。

直接传入信号时，`.text(&name)` 可以区分同一个信号的重复声明与换到另一个同值信号。切换记录会使旧的输入会话和待返回的粘贴操作失效。若读取逻辑封装为匿名计算，框架无法推断记录身份，请在外层用 `ui.key(...)` 传入稳定的记录 ID。见[输入回归测试](../include/tests/editing.rs)。

## 让框架处理窗口浮层

原来即使弹窗覆盖整个窗口也要传入窗口宽高。现在默认读取宿主视口。迁移工具保留显式尺寸以维持旧区域的行为。确定需要跟随窗口后可以手动去掉尺寸。

**之前**

```text
ui.dialog("detail", open.clone(), (300., 260.)).show_close(true);
ui.menu("tools", tools);
ui.snackbar("saved", visible, "Saved");
```

**现在**

```rust
use minecraftui::prelude::*;

let mut ui = Ui::new();
let open = ui.state(false);
let tools = ui.state(false);
let visible = ui.state(false);
ui.dialog().bind_open(&open).viewport((300., 260.)).show_close_button(true);
ui.menu().bind_open(&tools);
ui.snackbar("Saved").bind_open(&visible);
let mut scene = ui.mount();
scene.layout(Bounds { width: 480., height: 360., ..Default::default() });
assert!(!open.peek());
```

`ui.drawer()`、`ui.loading_mask()`、`ui.overlay()` 也支持独立的 `bind_open` 与 `viewport`。想自由排列弹窗内部的按钮、表单、滚动内容，使用 `ui.dialog().bind_open(&open).show(...)`。可从内部获取 `MinecraftDialogActions`，通过 `try_close` 统一执行关闭拦截。见 [自定义 View 和完整对话框](component-architecture.md)。

## 需要人工决定的结构变化

| 原实现 | 迁移方式 | 收益 |
| --- | --- | --- |
| `components/src/settings` 中的展示行与 `ui.setting_item(...)` | 参考 [Gallery 的业务 View](../apps/gallery/ui/src/views)，用普通函数组合 `ui.row()`、`ui.column()`、`ui.switch()` 等 | 应用决定内容和事件，框架保持通用 |
| 父行和行尾开关分别命中 | 父行 `bind_toggle`，原生子开关 `indicator`，独立操作使用自己的按钮 | 一次点击只写一次，键盘和辅助功能走同一入口 |
| 页面复制平台初始化、字体和文件选择逻辑 | [桌面 Application](../include/src/lib.rs)、[Android 入口](../include/src/android.rs) 和窗口服务 | 切换宿主时复用同一个 UI |
| 多个后端直接加入业务依赖 | 普通应用只依赖 `minecraftui`，自定义宿主可以关掉默认特性 | 纯逻辑测试可避开原生渲染库 |
| 依靠回调捕获长期有效的状态 | 组件内保存资源，异步结果通过 `ui.reply_to` 提交 | 已卸载或已被替换的请求不能覆盖新页面 |
| 旧的自由字符串或隐式本地状态 | 明确哪些值需要 `ui.saveable`，宿主负责保存和恢复快照 | 窗口重建可以恢复偏好，编辑草稿可单独丢弃 |

## 常用命名变化

| 旧接口 | 当前接口 |
| --- | --- |
| `MinecraftAppbar`、`ui.appbar` | `MinecraftAppBar`、`ui.app_bar` |
| `MinecraftTextarea`、`ui.textarea().rows` | `MinecraftTextArea`、`ui.text_area().min_rows` |
| 栅格 `MinecraftRow`、`MinecraftCol` | `MinecraftGridRow`、`MinecraftGridColumn` |
| `MinecraftButtonStyle`、`ButtonVariant` | `MinecraftButtonVariant`，`Green` 对应 `Primary`，`Gray` 对应 `Secondary` |
| `button.style`、`button.leading_icon` | `button.variant`、`button.icon` |
| `list.bind_single`、`list.bind_multiple` | `list.bind_selection`，绑定类型决定单选或多选 |
| `list_item.label`、`list_item.subtitle` | `list_item.title`、`list_item.description` |
| `number_input.bind_optional_value` | `number_input.bind_value` |
| `dialog.body_padding`、`dialog.action_padding` | `dialog.content_padding`、`dialog.actions_padding` |

完整签名以源码和生成的 API 参考为准。运行 [检查脚本](../scripts/Check.ps1) 的 `-Docs` 选项生成离线参考。发布前请逐项验证业务键、取消编辑、重复点击、焦点恢复和旋转后的窗口状态。
