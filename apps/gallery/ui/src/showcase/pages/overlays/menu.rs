//! 弹出菜单的内容与关闭行为示例。

use minecraftui::{MinecraftButtonStyle, MinecraftMenuItem, MinecraftSnackbarVariant, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftMenu",
    group: Group::Overlays,
    icon: "cut",
    supports_disabling: true,
    render: menu,
    properties: &[
        "label",
        "items",
        "icon_size",
        "location",
        "menu_width",
        "trigger_content",
        "close_on_content_click",
        "disabled",
        "elevation",
        "item",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_menu("world_actions", Signal::new(false))
    .label("More actions")
    .icon_size(20.0)
    .items(vec![MinecraftMenuItem::new("Open world").icon("mc-world")])
    .close_on_content_click(true);
"#,
};

fn menu(ui: &mut Ui, preview: &Preview) {
    let gallery = preview.clone();
    let items = || {
        [
            ("list_open", "mc-world"),
            ("list_create", "mc-plus"),
            ("list_import", "mc-download"),
        ]
        .into_iter()
        .map(|(id, icon)| {
            let pop = preview.pop.clone();
            let message = preview.text(id);
            MinecraftMenuItem::new(message.clone())
                .icon(icon)
                .disabled(id == "list_import")
                .on_click(move |_| {
                    pop.show(message.get(), 2200, MinecraftSnackbarVariant::Info);
                })
        })
        .collect()
    };
    ui.minecraft_menu("open", Signal::new(false))
        .icon_size(20.0)
        .items(items())
        .disabled(preview.disabled())
        .trigger_content(move |ui, open| {
            let menu = open.clone();
            ui.minecraft_button("action")
                .text(gallery.text("show_menu"))
                .style(MinecraftButtonStyle::Green)
                .disabled(gallery.disabled())
                .on_activate(move |_| {
                    menu.set(!menu.peek());
                });
        });
    ui.minecraft_menu("keep_open", Signal::new(false))
        .label(preview.text("menu_keep_open"))
        .items(items())
        .close_on_content_click(false)
        .disabled(preview.disabled());
    ui.minecraft_menu("disabled", Signal::new(false))
        .label(preview.text("state_disabled"))
        .disabled(true);
}
