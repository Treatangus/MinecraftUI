//! 挂载全屏覆盖层的演示入口。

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
    dsl: r#"
let open = Signal::new(false);
ui.minecraft_overlay("preview", open, (700.0, 500.0))
    .surface_size(320.0, 180.0)
    .modal(true)
    .content(|ui| { ui.minecraft_text("message").text("World preview"); });
"#,
};

fn overlay_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_overlay", &preview.feedback.overlay);
}
