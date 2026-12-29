/*! 图标选中动画示例。 */

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 图标选中框页的动画配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftIconFrame",
    group: Group::Basic,
    icon: "star",
    supports_disabling: false,
    render: icon_frame,
    properties: &["icon", "icon_size", "selected", "size"],
    events: &[],
    example: sample!(basic::icon_frame),
};

/** 演示图标选中时的边框动画。 */
fn icon_frame(ui: &mut Ui, preview: &Preview) {
    let selected = ui.state(true);
    ui.row().gap(12.0).content(|ui| {
        let worlds = selected.clone();
        ui.icon_frame("mc-x-ui-menu-worlds-tab")
            .size((48.0, 48.0))
            .icon_size(40.0)
            .selected(Binding::derive(move || worlds.get()));
        let servers = selected.clone();
        ui.icon_frame("mc-x-ui-menu-server-tab")
            .size((48.0, 48.0))
            .icon_size(32.0)
            .selected(Binding::derive(move || !servers.get()));
    });
    ui.button(preview.text("icon_frame_switch"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            selected.set(!selected.get());
        });
}
