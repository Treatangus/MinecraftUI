/*! 顶栏布局、文字按钮与图标按钮示例。 */

use minecraftui::{
    Layout, MinecraftAppBar, MinecraftAppBarButton, MinecraftAppBarIcon, MinecraftAppBarPosition,
    Node, Ui,
};

use super::example_support::{DemoAction, action_result, demo_heading, demo_width};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 应用栏页的标题与操作区布局。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAppBar",
    group: Group::Layout,
    icon: "menu",
    supports_disabling: false,
    render: app_bar,
    properties: &[
        "navigation_icon",
        "title_alignment",
        "leading_content",
        "title_content",
        "actions",
        "divider",
        "secondary_action",
        "title",
        "height",
        "position",
        "fixed",
        "order",
        "leading_width",
        "left_width",
        "right_width",
        "left",
        "content",
    ],
    events: &["on_navigation(FnMut())"],
    example: sample!(layout::app_bar),
};

/** 展示不同布局的应用栏。 */
fn app_bar(ui: &mut Ui, preview: &Preview) {
    let action = ui.state(None);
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

/** 为编辑器标题扣除两侧操作区所需的宽度。 */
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

/** 构建带编辑操作的应用栏。 */
fn editor_bar(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    let done = text_action(preview, action, "appbar_done");
    let done_width = done.measured_width_at_scale(&preview.text_metrics, preview.font_scale.get());
    let back = icon_action(preview, action, "chevron-left", "appbar_back");
    let width = demo_width(preview);
    let title_width = editor_title_width(preview);
    let toolbar = MinecraftAppBar::new()
        .title(preview.text("appbar_editor"))
        .fixed(false)
        .height(48.0);
    if width >= 44.0 + title_width + done_width {
        let toolbar = toolbar
            .leading_width(44.0)
            .leading_content(move || vec![square_action("back", back.clone(), 44.0)])
            .right_width(done_width)
            .actions(move || vec![text_action_node("done", done.clone(), done_width)]);
        ui.component(toolbar);
    } else if width >= 44.0 + title_width {
        let toolbar = toolbar
            .leading_width(44.0)
            .leading_content(move || vec![square_action("back", back.clone(), 44.0)]);
        ui.component(toolbar);
        text_action_bar(ui, "editor_actions", vec![("done", done, done_width)]);
    } else {
        ui.component(toolbar);
        let actions = MinecraftAppBar::new()
            .fixed(false)
            .leading_width(36.0)
            .leading_content(move || vec![square_action("back", back.clone(), 36.0)]);
        if width >= 36.0 + done_width {
            ui.component(
                actions
                    .right_width(done_width)
                    .actions(move || vec![text_action_node("done", done.clone(), done_width)]),
            );
        } else {
            ui.component(actions);
            text_action_bar(ui, "editor_actions", vec![("done", done, done_width)]);
        }
    }
}

/** 演示停靠在内容边缘的应用栏。 */
fn docked_bar(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    /* 停靠示例由内层布局保留底部位置，外层示例页继续正常滚动。 */
    let tools = icon_action(preview, action, "settings", "appbar_tools");
    ui.layout()
        .height(180.0)
        .app_bar(
            MinecraftAppBar::new()
                .position(MinecraftAppBarPosition::Bottom)
                .height(42.0)
                .title(preview.text("appbar_tools"))
                .right_width(38.0)
                .actions(move || vec![square_action("settings", tools.clone(), 38.0)]),
        )
        .content({
            let content = preview.clone();
            move |ui| {
                ui.text(content.text("appbar_preview_content")).padding(8.0);
            }
        });
}

/** 应用栏文字按钮页的操作属性。 */
pub(in crate::showcase) const APPBAR_BUTTON_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAppBarButton",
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
    events: &["on_activate(FnMut(InputSource))"],
    example: sample!(layout::app_bar_button),
};

/** 展示应用栏中的文字操作按钮。 */
fn appbar_button(ui: &mut Ui, preview: &Preview) {
    let action = ui.state(None);
    text_action_bars(ui, preview, &action);
    action_result(ui, preview, action);
}

/** 应用栏图标按钮页的操作属性。 */
pub(in crate::showcase) const APPBAR_ICON_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAppBarIcon",
    group: Group::Layout,
    icon: "pin",
    supports_disabling: true,
    render: appbar_icon,
    properties: &["icon", "icon_size", "tip", "disabled"],
    events: &["on_activate(FnMut(InputSource))"],
    example: sample!(layout::app_bar_icon),
};

/** 展示应用栏中的图标操作按钮。 */
fn appbar_icon(ui: &mut Ui, preview: &Preview) {
    let action = ui.state(None);
    icon_action_bars(ui, preview, &action);
    action_result(ui, preview, action);
}

/** 配置带文字的应用栏操作。 */
fn text_action(
    preview: &Preview,
    action: &DemoAction,
    label: &'static str,
) -> MinecraftAppBarButton {
    let action = action.clone();
    MinecraftAppBarButton::new()
        .text(preview.text(label))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            action.set(Some(label));
        })
}

/** 对比多种文字按钮的应用栏布局。 */
fn text_action_bars(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    let mut row: Vec<(&'static str, MinecraftAppBarButton, f32)> = Vec::new();
    let mut row_width = 0.0;
    let width = demo_width(preview);
    /* 每项保留足以显示标签的宽度。手机横屏重新合并为单行，竖屏在操作间换行。 */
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

/** 在应用栏中放置指定文字操作。 */
fn text_action_bar(
    ui: &mut Ui,
    id: &'static str,
    row: Vec<(&'static str, MinecraftAppBarButton, f32)>,
) {
    let width = row.iter().map(|(_, _, width)| width).sum();
    ui.key(format!("component:{}", id), |ui| {
        ui.component(
            MinecraftAppBar::new()
                .fixed(false)
                .right_width(width)
                .actions(move || {
                    row.iter()
                        .map(|(id, button, width)| text_action_node(id, button.clone(), *width))
                        .collect()
                }),
        );
    });
}

/** 构建文字操作对应的展示节点。 */
fn text_action_node(id: &str, button: MinecraftAppBarButton, width: f32) -> Node {
    button.into_node(
        id,
        Layout {
            width: Some(width),
            ..Layout::default()
        },
    )
}

/** 配置使用图标的应用栏操作。 */
fn icon_action(
    preview: &Preview,
    action: &DemoAction,
    icon: &'static str,
    label: &'static str,
) -> MinecraftAppBarIcon {
    let action = action.clone();
    MinecraftAppBarIcon::new()
        .icon(icon)
        .tip(preview.text(label))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            action.set(Some(label));
        })
}

/** 创建等宽高的应用栏按钮。 */
fn square_action(id: &str, icon: MinecraftAppBarIcon, side: f32) -> Node {
    icon.into_node(
        id,
        Layout {
            width: Some(side),
            ..Layout::default()
        },
    )
}

/** 对比不同图标操作的应用栏布局。 */
fn icon_action_bars(ui: &mut Ui, preview: &Preview, action: &DemoAction) {
    /** 方形操作按钮的示例边长。 */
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
    let bar = MinecraftAppBar::new()
        .title(preview.text("appbar_editor"))
        .fixed(false);
    let bar = if back_in_title {
        bar.leading_width(if menu_in_title { 2.0 * SIDE } else { SIDE })
            .leading_content(move || {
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
        ui.component(bar.right_width(2.0 * SIDE).actions(right));
    } else {
        ui.component(bar);
        let bar = MinecraftAppBar::new()
            .fixed(false)
            .right_width(2.0 * SIDE)
            .actions(right);
        if !back_in_title {
            ui.component(
                MinecraftAppBar::new()
                    .fixed(false)
                    .leading_width(2.0 * SIDE)
                    .leading_content(move || {
                        vec![
                            square_action("back", back.clone(), SIDE),
                            square_action("menu", menu.clone(), SIDE),
                        ]
                    }),
            );
            ui.component(bar);
        } else if !menu_in_title {
            ui.component(
                bar.leading_width(SIDE)
                    .leading_content(move || vec![square_action("menu", menu.clone(), SIDE)]),
            );
        } else {
            ui.component(bar);
        }
    }
}
