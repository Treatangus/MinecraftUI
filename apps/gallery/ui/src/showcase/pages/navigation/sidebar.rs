//! 三种侧边栏选中样式及其图标动画。

use minecraftui::{
    Binding, MinecraftIconSet, MinecraftListItem, MinecraftListSelectionStyle, MinecraftListStyle,
    MinecraftSidebar, MinecraftSidebarGroup, Signal, Ui,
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
        "style",
        "compact",
        "compact_labels",
        "selection_style",
        "icon_size",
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
    .width(MinecraftSidebar::COMPACT_WIDTH)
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
    .height(360.0)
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
    let compact = Signal::new(true);
    let labels = Signal::new(true);
    let raised = Signal::new(false);
    ui.minecraft_switch("toggle")
        .text(preview.text("sidebar_compact_mode"))
        .bind_checked(compact.clone());
    ui.minecraft_switch("labels")
        .text(preview.text("sidebar_compact_labels"))
        .bind_checked(labels.clone())
        .disabled(Binding::derive({
            let compact = compact.clone();
            move || !compact.get()
        }));
    ui.minecraft_switch("surface")
        .text(preview.text("sidebar_raised"))
        .bind_checked(raised.clone());

    let content = preview.clone();
    let current = Signal::new("settings_audio".to_owned());
    let offset = Signal::new(0.0);
    let labels = Binding::derive(move || labels.get());
    ui.scope("variants", move |ui| {
        let compact = compact.get();
        let surface = if raised.get() {
            MinecraftListStyle::Raised
        } else {
            MinecraftListStyle::Flat
        };
        let width = if compact {
            MinecraftSidebar::COMPACT_WIDTH
        } else {
            228.0
        };
        ui.column("examples").gap(10.0).content(|ui| {
            let group = |id: &'static str, entries: &[(&'static str, &str)]| {
                MinecraftSidebarGroup::new(
                    id,
                    content.text(id),
                    entries
                        .iter()
                        .map(|&(name, icon)| {
                            MinecraftListItem::new(name, content.text(name))
                                .icon(MinecraftIconSet::Color, icon)
                        })
                        .collect(),
                )
            };
            ui.minecraft_sidebar("settings")
                .width(width)
                .icon_size(28.0)
                .height(
                    crate::showcase::pages::layout::example_support::demo_height(&content) + 80.0,
                )
                .style(surface)
                .compact(compact)
                .compact_labels(labels.clone())
                .icon_selection_trail(true)
                .groups(vec![
                    group(
                        "settings_general",
                        &[
                            ("settings_audio", "sound-block"),
                            ("settings_account", "account"),
                        ],
                    ),
                    group(
                        "settings_resources",
                        &[
                            ("settings_resources", "resource-packs"),
                            ("settings_storage", "storage"),
                        ],
                    ),
                    group(
                        "navigation",
                        &[
                            ("sidebar_worlds", "ui-menu-worlds-tab"),
                            ("sidebar_servers", "ui-menu-server-tab"),
                        ],
                    ),
                ])
                .bind_scroll_offset(offset.clone())
                .bind_selection(current.clone())
                .disabled(content.disabled());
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
                    .style(surface)
                    .groups(vec![MinecraftSidebarGroup::new(
                        "navigation",
                        content.text("navigation"),
                        static_items.clone().into(),
                    )])
                    .compact(compact)
                    .compact_labels(labels.clone())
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
                    .style(surface)
                    .items(animated_items.clone().into())
                    .compact(compact)
                    .compact_labels(labels.clone())
                    .selection_style(style)
                    .icon_selection_trail(true)
                    .bind_selection(selection.clone())
                    .disabled(content.disabled());
            }
        });
    });
}
