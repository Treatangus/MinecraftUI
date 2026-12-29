/*! 三种侧边栏选中样式及其图标动画。 */

use minecraftui::{
    Binding, Length, MinecraftIconSet, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftListStyle, MinecraftSidebarGroup, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 侧边栏页的选中样式和图标属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSidebar",
    group: Group::Navigation,
    icon: "menu",
    supports_disabling: true,
    render,
    properties: &[
        "display_mode",
        "density",
        "header_content",
        "footer_content",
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
    events: &[
        "on_change(FnMut(MinecraftListEvent))",
        "on_activate(FnMut(MinecraftListEvent))",
    ],
    example: sample!(navigation::sidebar),
};

/** 对比侧边栏的三种选中效果及图标动画。 */
fn render(ui: &mut Ui, preview: &Preview) {
    let styles = [
        ("sidebar_outline", MinecraftListSelectionStyle::Outline),
        ("sidebar_accent", MinecraftListSelectionStyle::LeadingAccent),
        ("sidebar_fill", MinecraftListSelectionStyle::Fill),
    ];
    let selected = ui.state("all_ui".to_owned());
    /* 各动画示例独立选中，切换紧凑模式时保留当前值。 */
    let animated_selections = styles.map(|_| ui.state("worlds".to_owned()));
    let compact = ui.state(true);
    let labels = ui.state(true);
    let raised = ui.state(false);
    ui.switch()
        .text(preview.text("sidebar_compact_mode"))
        .bind_checked(&compact);
    ui.switch()
        .text(preview.text("sidebar_compact_labels"))
        .bind_checked(&labels)
        .disabled(Binding::derive({
            let compact = compact.clone();
            move || !compact.get()
        }));
    ui.switch()
        .text(preview.text("sidebar_raised"))
        .bind_checked(&raised);

    let content = preview.clone();
    let current = ui.state("settings_audio".to_owned());
    let offset = ui.state(0.0);
    let labels = Binding::derive(move || labels.get());
    ui.view(move |ui| {
        let compact = compact.get();
        let surface = if raised.get() {
            MinecraftListStyle::Raised
        } else {
            MinecraftListStyle::Flat
        };
        ui.column().gap(10.0).content(|ui| {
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
            ui.sidebar()
                .width(Length::Auto)
                .max_width(230.0)
                .icon_size(28.0)
                .height(Length::Auto)
                .max_height(460.0)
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
                .bind_scroll_offset(&offset)
                .bind_selection(&current)
                .disabled(content.disabled());
            ui.text(content.text("sidebar_icon_static")).font_size(18.0);
            let static_items = [
                ("all_ui", "overview_navigation", "grid"),
                ("icons", "icon_overview_navigation", "star"),
            ]
            .map(|(id, label, icon)| {
                MinecraftListItem::new(id, content.text(label)).icon(MinecraftIconSet::Normal, icon)
            });
            for (key, style) in styles {
                ui.key(key, |ui| {
                    ui.text(content.text(key));
                    ui.sidebar()
                        .width(Length::Auto)
                        .max_width(230.0)
                        .style(surface)
                        .groups(vec![MinecraftSidebarGroup::new(
                            "navigation",
                            content.text("navigation"),
                            static_items.clone().into(),
                        )])
                        .compact(compact)
                        .compact_labels(labels.clone())
                        .selection_style(style)
                        .bind_selection(&selected)
                        .disabled(content.disabled());
                });
            }
            ui.text(content.text("sidebar_icon_trail")).font_size(18.0);
            let animated_items = [
                MinecraftListItem::new("worlds", content.text("sidebar_worlds"))
                    .icon(MinecraftIconSet::Color, "mc-x-ui-menu-worlds-tab"),
                MinecraftListItem::new("servers", content.text("sidebar_servers"))
                    .icon(MinecraftIconSet::Color, "mc-x-ui-menu-server-tab"),
            ];
            for ((key, style), selection) in styles.into_iter().zip(&animated_selections) {
                ui.key(format!("trail:{key}"), |ui| {
                    ui.text(content.text(key));
                    ui.sidebar()
                        .width(Length::Auto)
                        .max_width(230.0)
                        .style(surface)
                        .items(animated_items.clone().into())
                        .compact(compact)
                        .compact_labels(labels.clone())
                        .selection_style(style)
                        .icon_selection_trail(true)
                        .bind_selection(selection)
                        .disabled(content.disabled());
                });
            }
        });
    });
}
