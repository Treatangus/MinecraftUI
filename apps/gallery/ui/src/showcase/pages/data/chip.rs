//! 标签的选中、移除与禁用示例。

use minecraftui::{Binding, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftChip",
    group: Group::Data,
    icon: "object-select",
    supports_disabling: true,
    render: chip,
    properties: &[
        "text",
        "selected",
        "closable",
        "color",
        "disabled",
        "font_size",
    ],
    events: &["on_click(FnMut())", "on_close(FnMut())"],
    dsl: r#"
ui.minecraft_chip("biome")
    .text("Forest")
    .selected(true)
    .closable(true);
"#,
};

fn chip(ui: &mut Ui, preview: &Preview) {
    let selected = Signal::new(false);
    let visible = Signal::new(true);
    let content = preview.clone();
    ui.scope("dismissible", move |ui| {
        if visible.get() {
            let (selected, select, close) = (selected.clone(), selected.clone(), visible.clone());
            ui.minecraft_chip("tag")
                .text(content.text("tag"))
                .closable(true)
                .selected(Binding::derive(move || selected.get()))
                .disabled(content.disabled())
                .on_click(move || {
                    select.set(!select.peek());
                })
                .on_close(move || {
                    close.set(false);
                });
        } else {
            let show = visible.clone();
            ui.minecraft_button("restore")
                .text(content.text("reset_preview"))
                .disabled(content.disabled())
                .on_activate(move |_| {
                    show.set(true);
                });
        }
    });
    ui.minecraft_chip("selected")
        .text(preview.text("radio_second"))
        .selected(true)
        .disabled(preview.disabled());
    ui.minecraft_chip("disabled")
        .text(preview.text("state_disabled"))
        .disabled(true);
}
