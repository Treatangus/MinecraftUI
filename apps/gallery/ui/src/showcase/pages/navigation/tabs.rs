//! 水平和垂直选项卡。

use minecraftui::{MinecraftTabActivation, MinecraftTabItem, MinecraftTabsDirection, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(super) const MODES: [&str; 2] = ["radio_first", "radio_second"];

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTabs",
    group: Group::Navigation,
    icon: "folder-closed",
    supports_disabling: true,
    render: tabs,
    properties: &[
        "items",
        "direction",
        "activation",
        "nav_width",
        "bind_selection",
        "content",
        "font_size",
        "disabled",
    ],
    events: &["on_change(FnMut(ValueChange<String>))"],
    dsl: r#"
ui.minecraft_tabs("game_mode")
    .items(vec![
        MinecraftTabItem::new("survival", "Survival"),
        MinecraftTabItem::new("creative", "Creative"),
    ])
    .content(|id, ui| { ui.minecraft_text("selected").text(id); });
"#,
};

fn tabs(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_tabs("horizontal")
        .items(tab_items(preview))
        .disabled(preview.disabled())
        .content(move |key, ui| tab_label(key, ui, &content));
    let content = preview.clone();
    ui.minecraft_tabs("vertical")
        .items(tab_items(preview))
        .direction(MinecraftTabsDirection::Vertical)
        .activation(MinecraftTabActivation::Manual)
        .disabled(preview.disabled())
        .content(move |key, ui| tab_label(key, ui, &content));
}

pub(super) fn tab_items(preview: &Preview) -> Vec<MinecraftTabItem> {
    MODES
        .iter()
        .map(|&key| MinecraftTabItem::new(key, preview.text(key)))
        .collect()
}

pub(super) fn tab_label(key: &str, ui: &mut Ui, preview: &Preview) {
    if let Some(&known) = MODES.iter().find(|&&mode| mode == key) {
        ui.minecraft_text("mode").text(preview.text(known));
    }
}
