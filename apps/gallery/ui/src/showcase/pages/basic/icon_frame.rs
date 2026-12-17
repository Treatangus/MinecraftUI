//! 图标选中动画示例。

use minecraftui::{Binding, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftIconFrame",
    group: Group::Basic,
    icon: "star",
    supports_disabling: false,
    render: icon_frame,
    properties: &["icon", "icon_size", "selected", "size"],
    events: &[],
    dsl: r#"
let selected = Signal::new(false);
let active = selected.clone();
ui.minecraft_icon_frame("worlds")
    .icon("mc-x-ui-menu-worlds-tab")
    .icon_size(40.0)
    .size((48.0, 48.0))
    .selected(Binding::derive(move || active.get()));
ui.minecraft_button("switch_selection")
    .text("Switch selection")
    .on_activate(move |_| { selected.set(!selected.get()); });
"#,
};

fn icon_frame(ui: &mut Ui, preview: &Preview) {
    let selected = Signal::new(true);
    ui.row("icons").gap(12.0).content(|ui| {
        let worlds = selected.clone();
        ui.minecraft_icon_frame("worlds")
            .size((48.0, 48.0))
            .icon("mc-x-ui-menu-worlds-tab")
            .icon_size(40.0)
            .selected(Binding::derive(move || worlds.get()));
        let servers = selected.clone();
        ui.minecraft_icon_frame("servers")
            .size((48.0, 48.0))
            .icon("mc-x-ui-menu-server-tab")
            .icon_size(32.0)
            .selected(Binding::derive(move || !servers.get()));
    });
    ui.minecraft_button("switch_selection")
        .text(preview.text("icon_frame_switch"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            selected.set(!selected.get());
        });
}
