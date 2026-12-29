/*! 标签的选中、移除与禁用示例。 */

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 标签块页的属性与操作事件。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftChip",
    group: Group::Data,
    icon: "object-select",
    supports_disabling: true,
    render: chip,
    properties: &[
        "compact",
        "display_only",
        "text",
        "selected",
        "closable",
        "color",
        "disabled",
        "font_size",
    ],
    events: &["on_activate(FnMut(InputSource))", "on_close(FnMut())"],
    example: sample!(data::chip),
};

/** 演示选中、移除及禁用状态的标签块。 */
fn chip(ui: &mut Ui, preview: &Preview) {
    ui.chip("68.0.1").compact(true).display_only(true);
    let selected = ui.state(false);
    let visible = ui.state(true);
    let content = preview.clone();
    ui.view(move |ui| {
        if visible.get() {
            let (selected, select, close) = (selected.clone(), selected.clone(), visible.clone());
            ui.chip(content.text("tag"))
                .closable(true)
                .selected(Binding::derive(move || selected.get()))
                .disabled(content.disabled())
                .on_activate(move |_| {
                    select.set(!select.peek());
                })
                .on_close(move || {
                    close.set(false);
                });
        } else {
            let show = visible.clone();
            ui.button(content.text("reset_preview"))
                .disabled(content.disabled())
                .on_activate(move |_| {
                    show.set(true);
                });
        }
    });
    ui.chip(preview.text("radio_second"))
        .selected(true)
        .disabled(preview.disabled());
    ui.chip(preview.text("state_disabled")).disabled(true);
}
