/*! 挂载全屏覆盖层的演示入口。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::open_demo;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftOverlay",
    group: Group::Overlays,
    icon: "eye",
    supports_disabling: false,
    render: overlay_demo,
    properties: &[
        "bind_open",
        "viewport",
        "location",
        "scrim",
        "modal",
        "surface_size",
        "close_on_overlay",
        "base",
        "content",
        "close_on_escape",
    ],
    events: &["on_close(FnMut())"],
    example: sample!(overlays::overlay),
};

fn overlay_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_overlay", &preview.feedback.overlay);
}
