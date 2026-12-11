//! Gallery 的顶栏、侧边导航和响应式布局。

use minecraftui::{
    Binding, Layout, Locale, MinecraftAppbar, MinecraftAppbarButton, MinecraftAppbarIcon, Ui,
};

use crate::locales::messages;

use super::{Preview, TOP_HEIGHT, catalog, page, sidebar};

const TOP_ICON_WIDTH: f32 = 46.0;
const TOP_TITLE_SPACE: f32 = 150.0;

pub(super) fn responsive(ui: &mut Ui, preview: &Preview) {
    let preview = preview.clone();
    ui.scope("responsive", move |ui| shell(ui, &preview));
}

fn shell(ui: &mut Ui, preview: &Preview) {
    let (width, _) = preview.viewport_size.get();
    let compact = preview.sidebar_compact(width);
    let side_width = preview.sidebar_width(width);
    let body = preview.clone();
    let side = preview.clone();
    let viewport = preview.viewport();
    let toolbar = toolbar(preview, width, compact);
    // 所有屏幕都使用同一个停靠侧区，主区保留共用边框。
    ui.minecraft_layout("shell")
        .viewport_height(Binding::derive(move || viewport.get().1))
        .bind_scroll_offset(preview.scroll.clone())
        .appbar("top", toolbar)
        .content(move |ui| page::content(ui, &body))
        .start_width(side_width)
        .start(move |ui| sidebar::navigation(ui, &side, compact));
    ui.minecraft_pop_host("notifications", preview.pop.clone());
}

fn toolbar(preview: &Preview, viewport_width: f32, compact: bool) -> MinecraftAppbar {
    let can_disable =
        catalog::find(&preview.page.get()).is_some_and(|page| page.supports_disabling);
    let locale = preview.clone();
    let language = preview.text("language");
    let language_width = MinecraftAppbarButton::new()
        .text(language.clone())
        .measured_width(&preview.text_metrics)
        .max(66.0);
    let lock_text_width = ["disable_all", "enable_all"]
        .into_iter()
        .map(|key| {
            MinecraftAppbarButton::new()
                .text(preview.text(key))
                .measured_width(&preview.text_metrics)
        })
        .fold(0.0, f32::max);
    // 宽度和文案变化时重新分配右侧空间，旋转后可从图标恢复为完整标签。
    let show_lock_text =
        viewport_width >= TOP_ICON_WIDTH + TOP_TITLE_SPACE + lock_text_width + language_width;
    let lock_width = if show_lock_text {
        lock_text_width
    } else {
        TOP_ICON_WIDTH
    };
    let navigation = preview.clone();
    let lock = preview.locked.clone();
    let lock_label = disable_text(preview);
    let lock_icon = Binding::derive({
        let lock = lock.clone();
        move || {
            if lock.get() {
                "locked"
            } else {
                "lock-unlocked"
            }
            .to_owned()
        }
    });
    let menu_label = if compact {
        preview.text("expand_navigation")
    } else {
        preview.text("collapse_navigation")
    };
    MinecraftAppbar::new()
        .title("MinecraftUI")
        .height(TOP_HEIGHT)
        .leading_width(TOP_ICON_WIDTH)
        .leading(move || {
            let state = navigation.compact.clone();
            vec![
                MinecraftAppbarIcon::new()
                    .icon("menu")
                    .tip(menu_label.clone())
                    .on_click(move || {
                        state.set(Some(!compact));
                    })
                    .into_node("navigation", Layout::default()),
            ]
        })
        .right_width(language_width + if can_disable { lock_width } else { 0.0 })
        .right(move || {
            let selected = locale.clone();
            let mut actions = Vec::with_capacity(2);
            if can_disable {
                let lock = lock.clone();
                let toggle = move || {
                    lock.set(!lock.peek());
                };
                let layout = Layout {
                    width: Some(lock_width),
                    ..Layout::default()
                };
                actions.push(if show_lock_text {
                    MinecraftAppbarButton::new()
                        .text(lock_label.clone())
                        .on_click(toggle)
                        .into_node("disable_examples", layout)
                } else {
                    MinecraftAppbarIcon::new()
                        .icon(lock_icon.clone())
                        .tip(lock_label.clone())
                        .on_click(toggle)
                        .into_node("disable_examples", layout)
                });
            }
            actions.push(
                MinecraftAppbarButton::new()
                    .text(language.clone())
                    .on_click(move || {
                        let next = match selected.locale.peek() {
                            Locale::En => Locale::ZhHans,
                            Locale::ZhHans => Locale::En,
                        };
                        let system = selected.language_preference.get().system;
                        // 切换回宿主语言时恢复跟随，后续系统语言变化可继续同步。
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
