/*! 水平和垂直选项卡。 */

use minecraftui::{Binding, MinecraftTabActivation, MinecraftTabItem, MinecraftTabsDirection, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 演示页签切换时使用的模式名称。 */
pub(super) const MODES: [&str; 2] = ["radio_first", "radio_second"];

/** 选项卡页的排列与导航属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTabs",
    group: Group::Navigation,
    icon: "folder-closed",
    supports_disabling: true,
    render: tabs,
    properties: &[
        "width_mode",
        "scrollable",
        "item_gap",
        "item_padding",
        "icon_position",
        "items",
        "icon_size",
        "direction",
        "activation",
        "nav_width",
        "bind_selection",
        "content",
        "font_size",
        "disabled",
    ],
    events: &[
        "on_change(FnMut(ValueChange<String>))",
        "on_close_request(FnMut(String))",
    ],
    example: sample!(navigation::tabs),
};

/** 对比横向和纵向排列的选项卡。 */
fn tabs(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let visible = ui.state(true);
    let read = visible.clone();
    let close = visible.clone();
    ui.tabs()
        .item_padding(5.)
        .scrollable(preview.example_width() >= 320.)
        .on_close_request(move |_| {
            close.set(false);
        })
        .icon_size(20.0)
        .items(vec![
            MinecraftTabItem::new(MODES[0], preview.text(MODES[0])).icon("mc-world"),
            MinecraftTabItem::new(MODES[1], preview.text(MODES[1]))
                .icon("mc-star")
                .icon_size(22.0)
                .closable(true)
                .visible(Binding::derive(move || read.get())),
        ])
        .disabled(preview.disabled())
        .content(move |key, ui| tab_label(key, ui, &content));
    let reset = preview.clone();
    ui.view(move |ui| {
        if !visible.get() {
            let restore = visible.clone();
            ui.button(reset.text(MODES[1]))
                .disabled(reset.disabled())
                .on_activate(move |_| {
                    restore.set(true);
                });
        }
    });
    let content = preview.clone();
    ui.tabs()
        .nav_width((preview.example_width() * 0.45).clamp(78., 160.))
        .items(tab_items(preview))
        .direction(MinecraftTabsDirection::Vertical)
        .activation(MinecraftTabActivation::Manual)
        .disabled(preview.disabled())
        .content(move |key, ui| tab_label(key, ui, &content));
}

/** 构造演示使用的页签列表。 */
pub(super) fn tab_items(preview: &Preview) -> Vec<MinecraftTabItem> {
    MODES
        .iter()
        .map(|&key| MinecraftTabItem::new(key, preview.text(key)))
        .collect()
}

/** 取得当前页签的显示标签。 */
pub(super) fn tab_label(key: &str, ui: &mut Ui, preview: &Preview) {
    if let Some(&known) = MODES.iter().find(|&&mode| mode == key) {
        ui.text(preview.text(known));
    }
}
