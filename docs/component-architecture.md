# 用 Ore UI 控件封装自定义 View

一个自定义 View 可以是接收 `&mut Ui` 的函数。先决定调用者关心的值和事件，再组合行、列和现成控件。页面、对话框和虚拟列表可以调用同一个函数。只有新的绘制或命中行为才需要实现 [Component 或 ElementExt](../core/runtime/examples/element.rs)。

## 创建桌面窗口

按照[项目接入说明](../README.md#快速开始)添加 `minecraftui` 依赖，保留默认特性。在 Windows 上还需要 MSVC 和 Windows SDK。首次构建需要下载依赖和匹配平台的 Skia 二进制包。

将下面的代码放入桌面项目的 `src/main.rs`，在应用目录执行 `cargo run`。`audio_settings` 只声明界面，`main` 负责创建窗口。

```rust,no_run
use minecraftui::prelude::*;

fn audio_settings(ui: &mut Ui) {
    let music = ui.state(true);
    let volume = ui.state(60_u8);

    ui.column().padding(16.).gap(8.).content(|ui| {
        ui.switch().text("背景音乐").bind_checked(&music);
        ui.text(volume.select(|v| format!("音量 {v}%")));
        ui.slider()
            .accessibility_label("音量")
            .range(0..=100)
            .bind_value(&volume)
            .disabled(music.select(|on| !on));
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new(audio_settings).run("MinecraftUI")
}
```

开关和滑块分别通过 `bind_checked` 和 `bind_value` 更新状态。`select` 根据音量生成百分比文案，根据开关状态决定滑块能否操作。禁用期间保留原来的音量。其他页面或弹窗也可直接调用 `audio_settings(ui)`。

## 整行开关与独立操作

目标是按行内任意空白或原生开关切换，点说明按钮只展开说明。整行拥有可访问的开关语义和一次值变更，末尾用 `MinecraftSwitch` 的指示模式显示同一信号。框架决定滑块、轨道标记和动画，业务行无需复制尺寸、手画 I/O 或额外播放音效。

```rust
use minecraftui::prelude::*;

fn switch_row(
    ui: &mut Ui,
    title: &'static str,
    enabled: &Signal<bool>,
    changed: impl FnMut(ValueChange<bool>) + 'static,
) {
    ui.row()
        .gap(8.)
        .padding(10.)
        .align(CrossAxisAlignment::Center)
        .accessibility_label(title)
        .bind_toggle(SemanticRole::Switch, enabled, changed)
        .content(|ui| {
            ui.icon("world").size((20., 20.));
            ui.text(title).wrap(true);
            ui.switch().indicator(enabled);
        });
}

let enabled = Signal::new(true);
let events = Signal::new(0_u32);
let count = events.clone();
let mut ui = Ui::new();
switch_row(&mut ui, "好友上线", &enabled, move |event| {
    assert_eq!((event.old_value, event.new_value), (true, false));
    count.set(count.peek() + 1);
});

let mut scene = ui.mount();
scene.layout(Bounds { width: 360., height: 200., ..Default::default() });
let target = scene.semantics().into_iter()
    .find(|node| node.role == SemanticRole::Switch).unwrap();
assert!(scene.activate_semantic(&target.path));
assert!(!enabled.get());
assert_eq!(events.get(), 1);
```

需要说明按钮时，在同一个 `content` 里继续声明 `ui.icon_button().on_activate(...)`。它有独立的点击和焦点目标，父行不会再切换。完整的 [notification_row](../apps/gallery/ui/src/views/notification.rs) 用 `NotificationEvent::Changed` 和 `NotificationEvent::Details` 区分业务动作。[调用者](../apps/gallery/ui/src/showcase/combinations/notifications.rs) 为两个实例分别提供状态，并记录事件来源。

若标题和开关有不同的用途，给开关使用 `.bind_checked(&enabled)`，让它处理自己的操作。只需要普通的可点击容器时，使用 `.on_activate(|source| …)`。鼠标、键盘、触摸、笔和辅助操作经过同一个激活入口。

## 同一个值有两种编辑方式

滑块和数字输入框都读写 `IntField`。范围、步长和初值在同一处声明，避免两个互相调用的变更回调。示例中每一组的信号在重新声明时保持不变。

```rust
use minecraftui::prelude::*;

fn sensitivity(ui: &mut Ui, amount: &IntField) {
    ui.row().align(CrossAxisAlignment::Center).gap(8.).content(|ui| {
        ui.slider().bind_field(amount);
        ui.number_input().width(104.).suffix("%").bind_field(amount);
    });
}

let mut ui = Ui::new();
let mouse = ui.remember(|| IntField::new(0..=200, 5, 100));
let camera = ui.remember(|| IntField::new(0..=200, 5, 65));
sensitivity(&mut ui, &mouse);
sensitivity(&mut ui, &camera);
let mut scene = ui.mount();
scene.layout(Bounds { width: 480., height: 260., ..Default::default() });
assert_eq!(scene.semantics().iter().filter(|n| n.role == SemanticRole::Slider).count(), 2);
```

[现场示例](../apps/gallery/ui/src/views/sensitivity.rs) 把数字框放在标题旁，让窄屏滑块有完整的拖动宽度。布局改变时保留同一套控件，优先使用 `.wrap(true)`，避免根据宽度分别声明两套输入框。

## 自定义 Dialog 内部布局

弹窗打开时复制一次已保存值。表单只编辑草稿，取消、系统返回、点击遮罩和外部关闭都不会提交。提交前先检查草稿和当前会话，关闭被拒绝时保留表单。`show` 的参数就是普通的 `&mut Ui`，可以自由决定标题、滚动内容和按钮的位置。

```rust
use minecraftui::{prelude::*, MinecraftDialogActions, MinecraftDialogCloseReason};

fn volume_dialog(ui: &mut Ui, open: &Signal<bool>, saved: &Signal<u8>) {
    let saved = saved.clone();
    ui.dialog().bind_open(open).width(420.).show(move |ui| {
        let draft = ui.remember(|| Signal::new(saved.peek()));
        let dialog = ui.require::<MinecraftDialogActions>();
        ui.column().gap(10.).content(|ui| {
            ui.text("声音设置").font_size(20.);
            ui.divider();
            ui.slider().range(0..=100).bind_value(&draft);
            ui.row().gap(8.).wrap(true).content(|ui| {
                let cancel = dialog.clone();
                ui.button("取消").on_activate(move |_| {
                    cancel.try_close(MinecraftDialogCloseReason::Cancel);
                });
                let target = saved.clone();
                ui.button("完成").on_activate(move |_| {
                    if dialog.try_close(MinecraftDialogCloseReason::Confirm) {
                        target.set(draft.peek());
                    }
                });
            });
        });
    });
}

let open = Signal::new(true);
let volume = Signal::new(65_u8);
let mut ui = Ui::new();
volume_dialog(&mut ui, &open, &volume);
let mut scene = ui.mount();
scene.layout(Bounds { width: 480., height: 380., ..Default::default() });
let cancel = scene.semantics().into_iter().find(|n| n.label == "取消").unwrap();
assert!(scene.activate_semantic(&cancel.path));
assert!(!open.peek());
assert_eq!(volume.peek(), 65);
```

[四路音量弹窗](../apps/gallery/ui/src/dialogs/audio.rs) 复用 [audio_fields](../apps/gallery/ui/src/views/audio.rs)。录入对象发生变化时用 `ui.key(record_id, …)` 隔离正在编辑的记录。需要异步保存时，先把保存请求关联到当前会话，成功后才尝试关闭。[对话框回归用例](../include/tests/custom_dialog.rs) 覆盖校验失败、重试、旧回调失效、拒绝关闭和焦点恢复。

## 状态放在哪里

| 使用场景 | 建议入口 | 原因 |
| --- | --- | --- |
| 只提供初值 | `.default_checked(true)` | 交互由控件管理，重声明不会重新设值 |
| 页面可拒绝修改 | `.checked(&value).on_change(...)` | 变更是候选值，页面决定是否写回 |
| 多处直接编辑同一值 | `.bind_checked(&value)` | 双向绑定和一次变更通知 |
| 行自己的说明展开状态 | `ui.state(false)` | 生命周期跟随当前组合 |
| 昂贵的局部对象、按记录初始化 | `ui.remember(...)`、`ui.remember_by(id, ...)` | 依赖未变就复用 |
| 需要保存的轻量偏好 | `ui.saveable("stable/key", initial)` | 显式键可以跨进程恢复，避免把任务和句柄放入快照 |
| 文件选择、搜索请求 | `ui.reply_to(&result)` | 卸载、换绑和取消后，旧结果无法覆盖新值 |
| 共享主题、服务、密度 | `ui.provide(...)`、`ui.inherited::<T>()`、`ui.require::<T>()` | 就近读取，函数只传必要的业务参数 |
| 需要订阅和释放资源 | `ui.effect(...)`、`ui.on_mount(...)`、`ui.on_unmount(...)` | 与挂载生命周期同步，减少回调泄漏 |

在 `ui.view(move |ui| …)` 中读取信号，可让局部区域单独刷新。列表前插、过滤、重排时用 `ui.items_by_key` 或 `ui.key`。`test_tag` 服务于测试查找，可重复，不能替代业务键。可见性切换保留实例，条件移除释放局部资源。示例见 [高级设置](../apps/gallery/ui/src/views/advanced.rs) 和 [模组操作](../apps/gallery/ui/src/views/mods.rs)。

## 让组合只关心使用的输入

普通业务函数可以直接调用。某个父视图频繁刷新且子项有明确输入时，给子项加 `ui.view_with` 边界。下面的行只关心好友通知这一项。修改音量会重新计算选择器，值不变时不会通知这一行。

```rust
use minecraftui::prelude::*;

fn summary(ui: &mut Ui, enabled: &bool) {
    ui.text(if *enabled { "好友上线提醒已开启" } else { "好友上线提醒已关闭" });
}

let preferences = Signal::new((true, 80_u8));
let enabled = preferences.select(|prefs| prefs.0);
let mut ui = Ui::new();
ui.view(move |ui| {
    ui.view_with(enabled.get(), summary);
});
let _scene = ui.mount();
preferences.set((true, 50));
assert_eq!(preferences.with(|prefs| prefs.1), 50);
```

需要合并多个信号时使用 `Binding::distinct(move || ...)`。比较参数要覆盖影响界面和事件处理的所有输入。如果回调捕获了行 ID、权限或服务对象，继续使用 `ui.view` 或把这些输入明确交给子项。列表的 `ui.key` 仍负责确定身份。可比较输入只决定是否需要再次执行声明。

页面切换时，`ui.saveable("friends", true)` 和 `ui.saveable_scroll("list")` 跟随本次入栈记录。应用级设置放在导航外部，临时展开状态随 `ui.state` 卸载。完整代码见[导航示例](../include/examples/navigation.rs)。

[架构分层](architecture.md) · [迁移说明](MIGRATION.md) · [代码规范](../CONTRIBUTING.md)
