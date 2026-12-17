//! 纯文字、静态图标与图标选中动画。

use minecraftui::{MinecraftButtonTabsStyle, MinecraftTabActivation, MinecraftTabItem, Ui};

use super::tabs::{MODES, tab_items, tab_label};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftButtonTabs",
    group: Group::Navigation,
    icon: "marquee-add",
    supports_disabling: true,
    render: button_tabs,
    properties: &[
        "items",
        "title",
        "style",
        "icon_size",
        "icon_selection_trail",
        "activation",
        "font_size",
        "disabled",
        "bind_selection",
        "content",
    ],
    events: &["on_change(FnMut(ValueChange<String>))"],
    dsl: r#"
ui.minecraft_button_tabs("inventory")
    .title("Inventory")
    .style(MinecraftButtonTabsStyle::Black)
    .icon_size(28.0)
    .items(vec![
        MinecraftTabItem::new("worlds", "Worlds").icon("mc-x-ui-menu-worlds-tab"),
        MinecraftTabItem::new("servers", "Servers").icon("mc-x-ui-menu-server-tab"),
    ])
    .icon_selection_trail(true);
"#,
};

fn button_tabs(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_button_tabs("buttons")
        .title(preview.text("button_tabs_text"))
        .items(tab_items(preview))
        .disabled(preview.disabled())
        .content(move |key, ui| tab_label(key, ui, &content));
    // 两组使用同一黑色预设和素材，方便直接比较选中效果。
    let icon_items = || {
        vec![
            MinecraftTabItem::new("worlds", preview.text("button_tabs_worlds"))
                .icon("mc-x-ui-menu-worlds-tab"),
            MinecraftTabItem::new("servers", preview.text("button_tabs_servers"))
                .icon("mc-x-ui-menu-server-tab"),
        ]
    };
    ui.minecraft_button_tabs("static-icons")
        .title(preview.text("button_tabs_static_icons"))
        .style(MinecraftButtonTabsStyle::Black)
        .items(icon_items())
        .disabled(preview.disabled());
    ui.minecraft_button_tabs("animated-icons")
        .title(preview.text("button_tabs_animated_icons"))
        .icon_size(28.0)
        .style(MinecraftButtonTabsStyle::Black)
        .items(icon_items())
        .icon_selection_trail(true)
        .disabled(preview.disabled());
    let content = preview.clone();
    ui.minecraft_button_tabs("colored")
        .title(preview.text("tab_colored"))
        .items(vec![
            MinecraftTabItem::new(MODES[0], preview.text(MODES[0])).color(0xff48638d),
            MinecraftTabItem::new(MODES[1], preview.text(MODES[1])).color(0xff8143be),
        ])
        .activation(MinecraftTabActivation::Manual)
        .disabled(preview.disabled())
        .content(move |key, ui| tab_label(key, ui, &content));
    ui.minecraft_button_tabs("disabled")
        .title(preview.text("state_disabled"))
        .items(tab_items(preview))
        .disabled(true);
}
