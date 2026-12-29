/*! 弹出菜单的内容与关闭行为示例。 */

use minecraftui::{MinecraftButtonVariant, MinecraftMenuItem, MinecraftSnackbarVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 弹出菜单页的条目和关闭配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftMenu",
    group: Group::Overlays,
    icon: "cut",
    supports_disabling: true,
    render: menu,
    properties: &[
        "bind_open",
        "MinecraftMenuItem.shortcut",
        "MinecraftMenuItem.danger",
        "MinecraftMenuItem.close_on_select",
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
    example: sample!(overlays::menu),
};

/** 演示弹出菜单的内容与关闭行为。 */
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
                .on_activate(move |_| {
                    pop.show(message.get(), 2200, MinecraftSnackbarVariant::Info);
                })
        })
        .collect()
    };
    ui.menu()
        .icon_size(20.0)
        .items(items())
        .disabled(preview.disabled())
        .trigger_content(move |ui, open| {
            ui.button(gallery.text("show_menu"))
                .variant(MinecraftButtonVariant::Primary)
                .disabled(gallery.disabled())
                .on_activate(move |_| {
                    open.set(!open.peek());
                });
        });
    ui.menu()
        .label(preview.text("menu_keep_open"))
        .items(items())
        .close_on_content_click(false)
        .disabled(preview.disabled());
    let selected = ui.state("first".to_owned());
    let music = ui.state(true);
    ui.menu()
        .menu_width(245.)
        .label(preview.text("settings_title"))
        .disabled(preview.disabled())
        .items(vec![
            MinecraftMenuItem::header(preview.text("settings_audio")),
            MinecraftMenuItem::checkbox(preview.text("settings_music"), music)
                .close_on_select(false),
            MinecraftMenuItem::divider(),
            MinecraftMenuItem::radio(preview.text("radio_first"), "first", selected.clone()),
            MinecraftMenuItem::radio(preview.text("radio_second"), "second", selected),
        ]);
    ui.menu()
        .label(preview.text("state_disabled"))
        .disabled(true);
}
