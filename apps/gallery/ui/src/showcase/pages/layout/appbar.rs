//! 顶栏布局、文字按钮与图标按钮示例。

use minecraftui::{
    Layout, MinecraftAppbar, MinecraftAppbarButton, MinecraftAppbarIcon, MinecraftAppbarPosition,
    Node, Signal, Ui,
};

use super::example_support::{DemoAction, action_result, demo_heading, demo_width};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAppbar",
    group: Group::Layout,
    icon: "menu",
    supports_disabling: false,
    render: appbar,
    properties: &[
        "title",
        "height",
        "position",
        "fixed",
        "order",
        "leading_width",
        "left_width",
        "right_width",
        "leading",
        "left",
        "content",
        "right",
    ],
    events: &[],
    dsl: r#"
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
"#,
};

fn appbar(ui: &mut Ui, preview: &Preview) {
    let action = Signal::new(None);
    demo_heading(ui, preview, "appbar_inline");
    editor_bar(ui, preview, &action);
    demo_heading(ui, preview, "appbar_text_actions");
    text_action_bars(ui, preview, &action);
    demo_heading(ui, preview, "appbar_icon_actions");
    icon_action_bars(ui, preview, &action);
    demo_heading(ui, preview, "appbar_bottom");
    docked_bar(ui, preview, &action);
    action_result(ui, preview, action);
}

fn editor_title_width(preview: &Preview) -> f32 {
    let title = preview.text("appbar_editor").get();
    let size = 16.0 * preview.font_scale.get();
    preview
        .text_metrics
        .measure(&title, size, f32::INFINITY)
        .width()
        .ceil()
        + 25.0
}

fn editor_bar(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    let done = text_action(preview, action, "appbar_done");
    let done_width = done.measured_width_at_scale(&preview.text_metrics, preview.font_scale.get());
    let back = icon_action(preview, action, "chevron-left", "appbar_back");
    let width = demo_width(preview);
    let title_width = editor_title_width(preview);
    let toolbar = MinecraftAppbar::new()
        .title(preview.text("appbar_editor"))
        .fixed(false)
        .height(48.0);
    if width >= 44.0 + title_width + done_width {
        let toolbar = toolbar
            .leading_width(44.0)
            .leading(move || vec![square_action("back", back.clone(), 44.0)])
            .right_width(done_width)
            .right(move || vec![text_action_node("done", done.clone(), done_width)]);
        ui.component("editor", toolbar);
    } else if width >= 44.0 + title_width {
        let toolbar = toolbar
            .leading_width(44.0)
            .leading(move || vec![square_action("back", back.clone(), 44.0)]);
        ui.component("editor", toolbar);
        text_action_bar(ui, "editor_actions", vec![("done", done, done_width)]);
    } else {
        ui.component("editor", toolbar);
        let actions = MinecraftAppbar::new()
            .fixed(false)
            .leading_width(36.0)
            .leading(move || vec![square_action("back", back.clone(), 36.0)]);
        if width >= 36.0 + done_width {
            ui.component(
                "editor_actions",
                actions
                    .right_width(done_width)
                    .right(move || vec![text_action_node("done", done.clone(), done_width)]),
            );
        } else {
            ui.component("editor_back", actions);
            text_action_bar(ui, "editor_actions", vec![("done", done, done_width)]);
        }
    }
}

fn docked_bar(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    // 停靠示例由内层布局保留底部位置，外层示例页继续正常滚动。
    let tools = icon_action(preview, action, "settings", "appbar_tools");
    ui.minecraft_layout("docked_view")
        .height(180.0)
        .appbar(
            "tools",
            MinecraftAppbar::new()
                .position(MinecraftAppbarPosition::Bottom)
                .height(42.0)
                .title(preview.text("appbar_tools"))
                .right_width(38.0)
                .right(move || vec![square_action("settings", tools.clone(), 38.0)]),
        )
        .content({
            let content = preview.clone();
            move |ui| {
                ui.minecraft_text("body")
                    .padding(8.0)
                    .text(content.text("appbar_preview_content"));
            }
        });
}

pub(in crate::showcase) const APPBAR_BUTTON_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAppbarButton",
    group: Group::Layout,
    icon: "session",
    supports_disabling: true,
    render: appbar_button,
    properties: &[
        "text",
        "icon",
        "icon_size",
        "color",
        "disabled",
        "tip",
        "content",
    ],
    events: &["on_click(FnMut())"],
    dsl: r#"
ui.minecraft_appbar_button("save")
    .text("Social")
    .icon("friends")
    .icon_size(20.0)
    .tip("Open social features")
    .on_click(|| { /* Save */ });
"#,
};

fn appbar_button(ui: &mut Ui, preview: &Preview) {
    let action = Signal::new(None);
    text_action_bars(ui, preview, &action);
    action_result(ui, preview, action);
}

pub(in crate::showcase) const APPBAR_ICON_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAppbarIcon",
    group: Group::Layout,
    icon: "pin",
    supports_disabling: true,
    render: appbar_icon,
    properties: &["icon", "icon_size", "tip", "disabled"],
    events: &["on_click(FnMut())"],
    dsl: r#"
ui.minecraft_appbar_icon("menu")
    .icon("menu")
    .icon_size(24.0)
    .tip("Open navigation")
    .on_click(|| { /* Toggle navigation */ });
"#,
};

fn appbar_icon(ui: &mut Ui, preview: &Preview) {
    let action = Signal::new(None);
    icon_action_bars(ui, preview, &action);
    action_result(ui, preview, action);
}

fn text_action(
    preview: &Preview,
    action: &DemoAction,
    label: &'static str,
) -> MinecraftAppbarButton {
    let action = action.clone();
    MinecraftAppbarButton::new()
        .text(preview.text(label))
        .disabled(preview.disabled())
        .on_click(move || {
            action.set(Some(label));
        })
}

fn text_action_bars(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    let mut row: Vec<(&'static str, MinecraftAppbarButton, f32)> = Vec::new();
    let mut row_width = 0.0;
    let width = demo_width(preview);
    // 每项保留足以显示标签的宽度。手机横屏重新合并为单行，竖屏在操作间换行。
    for (key, button) in [
        ("appbar_save", text_action(preview, action, "appbar_save")),
        (
            "appbar_social",
            text_action(preview, action, "appbar_social")
                .icon("friends")
                .icon_size(20.0)
                .tip(preview.text("appbar_social_tip")),
        ),
        (
            "appbar_world",
            text_action(preview, action, "appbar_world")
                .icon("world")
                .color(0xff3c8527),
        ),
        (
            "appbar_settings",
            text_action(preview, action, "appbar_settings")
                .icon("settings")
                .disabled(true),
        ),
    ] {
        let needed =
            button.measured_width_at_scale(&preview.text_metrics, preview.font_scale.get());
        if !row.is_empty() && row_width + needed > width {
            let id = row[0].0;
            text_action_bar(ui, id, std::mem::take(&mut row));
            row_width = 0.0;
        }
        row.push((key, button, needed));
        row_width += needed;
    }
    text_action_bar(ui, row[0].0, row);
}

fn text_action_bar(
    ui: &mut Ui,
    id: &'static str,
    row: Vec<(&'static str, MinecraftAppbarButton, f32)>,
) {
    let width = row.iter().map(|(_, _, width)| width).sum();
    ui.component(
        id,
        MinecraftAppbar::new()
            .fixed(false)
            .right_width(width)
            .right(move || {
                row.iter()
                    .map(|(id, button, width)| text_action_node(id, button.clone(), *width))
                    .collect()
            }),
    );
}

fn text_action_node(id: &str, button: MinecraftAppbarButton, width: f32) -> Node {
    button.into_node(
        id,
        Layout {
            width: Some(width),
            ..Layout::default()
        },
    )
}

fn icon_action(
    preview: &Preview,
    action: &DemoAction,
    icon: &'static str,
    label: &'static str,
) -> MinecraftAppbarIcon {
    let action = action.clone();
    MinecraftAppbarIcon::new()
        .icon(icon)
        .tip(preview.text(label))
        .disabled(preview.disabled())
        .on_click(move || {
            action.set(Some(label));
        })
}

fn square_action(id: &str, icon: MinecraftAppbarIcon, side: f32) -> Node {
    icon.into_node(
        id,
        Layout {
            width: Some(side),
            ..Layout::default()
        },
    )
}

fn icon_action_bars(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    const SIDE: f32 = 36.0;
    let width = demo_width(preview);
    let title_width = editor_title_width(preview);
    let back = icon_action(preview, action, "chevron-left", "appbar_back");
    let menu = icon_action(preview, action, "menu", "navigation").icon_size(20.0);
    let undo = icon_action(preview, action, "undo", "appbar_undo");
    let redo = icon_action(preview, action, "redo", "appbar_redo").disabled(true);

    let back_in_title = width >= title_width + SIDE;
    let menu_in_title = width >= title_width + 2.0 * SIDE;
    let undo_in_title = width >= title_width + 4.0 * SIDE;
    let (title_back, title_menu) = (back.clone(), menu.clone());
    let bar = MinecraftAppbar::new()
        .title(preview.text("appbar_editor"))
        .fixed(false);
    let bar = if back_in_title {
        bar.leading_width(if menu_in_title { 2.0 * SIDE } else { SIDE })
            .leading(move || {
                let mut items = vec![square_action("back", title_back.clone(), SIDE)];
                if menu_in_title {
                    items.push(square_action("menu", title_menu.clone(), SIDE));
                }
                items
            })
    } else {
        bar
    };
    let right = move || {
        vec![
            square_action("undo", undo.clone(), SIDE),
            square_action("redo", redo.clone(), SIDE),
        ]
    };
    if undo_in_title {
        ui.component("icon_bar", bar.right_width(2.0 * SIDE).right(right));
    } else {
        ui.component("icon_bar", bar);
        let bar = MinecraftAppbar::new()
            .fixed(false)
            .right_width(2.0 * SIDE)
            .right(right);
        if !back_in_title {
            ui.component(
                "icon_navigation",
                MinecraftAppbar::new()
                    .fixed(false)
                    .leading_width(2.0 * SIDE)
                    .leading(move || {
                        vec![
                            square_action("back", back.clone(), SIDE),
                            square_action("menu", menu.clone(), SIDE),
                        ]
                    }),
            );
            ui.component("icon_tools", bar);
        } else if !menu_in_title {
            ui.component(
                "icon_tools",
                bar.leading_width(SIDE)
                    .leading(move || vec![square_action("menu", menu.clone(), SIDE)]),
            );
        } else {
            ui.component("icon_tools", bar);
        }
    }
}
