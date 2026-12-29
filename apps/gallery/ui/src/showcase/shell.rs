/*! Gallery 的顶栏、侧边导航和响应式布局。 */

use minecraftui::{
    Binding, Layout, Length, Locale, MinecraftAppBar, MinecraftAppBarButton, MinecraftAppBarIcon,
    MinecraftScrollbarPlacement, Ui,
};

use crate::locales::messages;

use super::{Preview, TOP_HEIGHT, catalog, page, sidebar};

/** 顶栏为标题保留的宽度。 */
const TOP_TITLE_SPACE: f32 = 150.0;

/** 随可用宽度切换展示页的响应式布局。 */
pub(super) fn responsive(ui: &mut Ui, preview: &Preview) {
    let preview = preview.clone();
    ui.view(move |ui| shell(ui, &preview));
}

/** 组装展示应用的顶栏、导航和当前内容。 */
fn shell(ui: &mut Ui, preview: &Preview) {
    let (width, _) = preview.viewport_size.get();
    let compact = preview.sidebar_compact(width);
    let side_width = preview.sidebar_width(width);
    let body = preview.clone();
    let side = preview.clone();
    let insets = preview.toolbar_insets.get();
    let toolbar = toolbar(preview, width, compact);
    /* 布局器先测量顶栏，再将剩余高度交给侧栏与主区。 */
    let layout = ui
        .layout()
        .size((Length::Fill, Length::Fill))
        .scrollbar_placement(MinecraftScrollbarPlacement::OverlayWithTrack)
        .bind_scroll_offset(preview.content_scroll())
        .top(move |ui| {
            /* 背景延伸到屏幕边缘，按钮保留原有高度与命中区域。 */
            ui.component(toolbar.clone())
                .test_tag("toolbar")
                .height(TOP_HEIGHT + insets.top)
                .padding(insets);
        })
        .content(move |ui| page::content(ui, &body));
    if side_width > 0. {
        layout.start_width(side_width).start(move |ui| {
            let side = side.clone();
            ui.view(move |ui| sidebar::navigation(ui, &side, compact));
        });
    }
    ui.pop_host(preview.pop.clone())
        .max_visible(3)
        .duplicate_policy(minecraftui::MinecraftDuplicatePolicy::Merge);
}

/** 根据视口宽度与紧凑模式选择顶栏操作布局。 */
fn toolbar(preview: &Preview, viewport_width: f32, compact: bool) -> MinecraftAppBar {
    let bar = MinecraftAppBar::new()
        .title("MinecraftUI")
        .height(TOP_HEIGHT);
    let bar = if cfg!(target_os = "android") && viewport_width > preview.viewport_size.get().1 {
        bar.title_alignment(minecraftui::MainAxisAlignment::Center)
    } else {
        bar
    };
    let icon_width = bar.action_height();
    let tool_width = if cfg!(feature = "inspector") {
        icon_width
    } else {
        0.
    };
    let can_disable =
        catalog::find(&preview.nav.current()).is_some_and(|page| page.supports_disabling);
    let locale = preview.clone();
    let language = preview.text("language");
    let language_width = MinecraftAppBarButton::new()
        .text(language.clone())
        .measured_width_at_scale(&preview.text_metrics, preview.font_scale.get())
        .max(66.0);
    let lock_text_width = ["disable_all", "enable_all"]
        .into_iter()
        .map(|key| {
            MinecraftAppBarButton::new()
                .text(preview.text(key))
                .measured_width_at_scale(&preview.text_metrics, preview.font_scale.get())
        })
        .fold(0.0, f32::max);
    /* 宽度和文案变化时重新分配右侧空间，旋转后可从图标恢复为完整标签。 */
    let insets = preview.toolbar_insets.get();
    let show_lock_text = viewport_width - insets.left - insets.right
        >= icon_width + tool_width + TOP_TITLE_SPACE + lock_text_width + language_width;
    let lock_width = if show_lock_text {
        lock_text_width
    } else {
        icon_width
    };
    let navigation = preview.clone();
    let lock = preview.locked.clone();
    let lock_label = disable_text(preview);
    let menu_label = if compact {
        preview.text("expand_navigation")
    } else {
        preview.text("collapse_navigation")
    };
    bar.leading_content(move || {
        let state = navigation.clone();
        vec![
            MinecraftAppBarIcon::new()
                .icon("menu")
                .tip(menu_label.clone())
                .on_activate(move |_| {
                    state.toggle_sidebar(viewport_width);
                })
                .into_node("navigation", Layout::default()),
        ]
    })
    .right_width(language_width + tool_width + if can_disable { lock_width } else { 0.0 })
    .actions(move || {
        let selected = locale.clone();
        let mut actions = Vec::with_capacity(3);
        #[cfg(feature = "inspector")]
        {
            let inspector = locale.inspector.clone();
            let label = if locale.locale.get() == minecraftui::Locale::ZhHans {
                "检查控件"
            } else {
                "Inspector"
            };
            actions.push(
                MinecraftAppBarIcon::new()
                    .icon("magnifying-glass")
                    .icon_size(20.)
                    .tip(label)
                    .on_activate(move |_| inspector.open())
                    .into_node(
                        "inspector",
                        Layout {
                            width: Some(icon_width),
                            ..Default::default()
                        },
                    ),
            );
        }
        if can_disable {
            let toggle_lock = lock.clone();
            let toggle = move |_| {
                toggle_lock.set(!toggle_lock.peek());
            };
            let layout = Layout {
                width: Some(lock_width),
                ..Layout::default()
            };
            actions.push(if show_lock_text {
                MinecraftAppBarButton::new()
                    .text(lock_label.clone())
                    .on_activate(toggle)
                    .into_node("disable_examples", layout)
            } else {
                /* 两个素材的锁身均宽 16，按各自原始画布绘制以保持锁身和锁孔对齐。 */
                let (icon, size) = if lock.get() {
                    ("locked", 16.0)
                } else {
                    ("lock-unlocked", 24.0)
                };
                MinecraftAppBarIcon::new()
                    .icon(icon)
                    .icon_size(size)
                    .tip(lock_label.clone())
                    .on_activate(toggle)
                    .into_node("disable_examples", layout)
            });
        }
        actions.push(
            MinecraftAppBarButton::new()
                .text(language.clone())
                .on_activate(move |_| {
                    let next = match selected.locale.peek() {
                        Locale::En => Locale::ZhHans,
                        Locale::ZhHans => Locale::En,
                    };
                    let system = selected.language_preference.get().system;
                    /* 切换回宿主语言时恢复跟随，后续系统语言变化可继续同步。 */
                    selected.select_language((next != system).then_some(next));
                })
                .into_node(
                    "language",
                    Layout {
                        width: Some(language_width),
                        ..Layout::default()
                    },
                ),
        );
        actions
    })
}

/** 生成随禁用状态变化的操作标签。 */
fn disable_text(preview: &Preview) -> Binding<String> {
    let (locale, locked) = (preview.locale.clone(), preview.locked.clone());
    Binding::derive(move || {
        messages()
            .message(
                locale.get(),
                if locked.get() {
                    "enable_all"
                } else {
                    "disable_all"
                },
            )
            .to_owned()
    })
}
