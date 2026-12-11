//! 三种侧边栏选中样式及其图标动画。

use minecraftui::{
    MinecraftIconSet, MinecraftListItem, MinecraftListSelectionStyle, MinecraftSidebar,
    MinecraftSidebarGroup, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSidebar",
    group: Group::Navigation,
    icon: "menu",
    supports_disabling: true,
    render: render,
    properties: &[
        "items",
        "groups",
        "compact",
        "selection_style",
        "icon_selection_trail",
        "disabled",
        "bind_selection",
        "viewport_height",
        "bind_scroll_offset",
    ],
    events: &["on_change(FnMut(MinecraftListEvent))"],
    dsl: r#"
let selected = Signal::new("home".to_owned());
ui.minecraft_sidebar("navigation")
    .width(220.0)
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
    .selection_style(MinecraftListSelectionStyle::LeadingAccent)
    .viewport_height(300.0)
    .bind_selection(selected)
    .on_change(|event| { /* Navigate to event.value */ });
"#,
};

fn render(ui: &mut Ui, preview: &Preview) {
    let styles = [
        ("sidebar_outline", MinecraftListSelectionStyle::Outline),
        ("sidebar_accent", MinecraftListSelectionStyle::LeadingAccent),
        ("sidebar_fill", MinecraftListSelectionStyle::Fill),
    ];
    let selected = Signal::new("all_ui".to_owned());
    // 各动画示例独立选中，切换紧凑模式时保留当前值。
    let animated_selections = styles.map(|_| Signal::new("worlds".to_owned()));
    let compact = Signal::new(false);
    ui.minecraft_switch("toggle")
        .text(preview.text("sidebar_compact_mode"))
        .bind_checked(compact.clone());

    let content = preview.clone();
    ui.scope("variants", move |ui| {
        let compact = compact.get();
        let width = if compact {
            MinecraftSidebar::COMPACT_WIDTH
        } else {
            228.0
        };
        ui.column("examples").gap(10.0).content(|ui| {
            ui.minecraft_text("label_static")
                .font_size(18.0)
                .text(content.text("sidebar_icon_static"));
            let static_items = [
                ("all_ui", "overview_navigation", "grid"),
                ("icons", "icon_overview_navigation", "star"),
            ]
            .map(|(id, label, icon)| {
                MinecraftListItem::new(id, content.text(label)).icon(MinecraftIconSet::Normal, icon)
            });
            for (key, style) in styles {
                ui.minecraft_text(format!("label_{key}"))
                    .text(content.text(key));
                ui.minecraft_sidebar(key)
                    .width(width)
                    .groups(vec![MinecraftSidebarGroup::new(
                        "navigation",
                        content.text("navigation"),
                        static_items.clone().into(),
                    )])
                    .compact(compact)
                    .selection_style(style)
                    .bind_selection(selected.clone())
                    .disabled(content.disabled());
            }
            ui.minecraft_text("label_icon_trail")
                .font_size(18.0)
                .text(content.text("sidebar_icon_trail"));
            let animated_items = [
                MinecraftListItem::new("worlds", content.text("sidebar_worlds"))
                    .icon(MinecraftIconSet::Color, "mc-x-ui-menu-worlds-tab"),
                MinecraftListItem::new("servers", content.text("sidebar_servers"))
                    .icon(MinecraftIconSet::Color, "mc-x-ui-menu-server-tab"),
            ];
            for ((key, style), selection) in styles.into_iter().zip(&animated_selections) {
                ui.minecraft_text(format!("label_{key}_trail"))
                    .text(content.text(key));
                ui.minecraft_sidebar(format!("{key}_trail"))
                    .width(width)
                    .items(animated_items.clone().into())
                    .compact(compact)
                    .selection_style(style)
                    .icon_selection_trail(true)
                    .bind_selection(selection.clone())
                    .disabled(content.disabled());
            }
        });
    });
}
