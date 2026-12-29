/*! 临时、持久和常驻抽屉示例。 */

use minecraftui::{MinecraftDrawerMode, MinecraftOverlayLocation, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::open_demo;

/** 抽屉页的停靠和开闭属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDrawer",
    group: Group::Layout,
    icon: "exit",
    supports_disabling: false,
    render: drawer_demo,
    properties: &[
        "bind_open",
        "viewport",
        "mode",
        "location",
        "drawer_size",
        "collapse_below",
        "title",
        "bind_scroll_offset",
        "base",
        "content",
        "footer",
        "close_label",
        "close_on_overlay",
        "close_on_escape",
        "header",
    ],
    events: &["on_close(FnMut())"],
    example: sample!(layout::drawer),
};

/** 演示临时、持久和常驻抽屉。 */
fn drawer_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_drawer", &preview.feedback.drawer);
    let open = ui.state(true);
    let toggle = open.clone();
    ui.button(preview.text("drawer_toggle"))
        .on_activate(move |_| {
            toggle.set(!toggle.peek());
        });
    let width = (preview.example_width() - 20.0).max(0.0);
    for (label, location, mode) in [
        (
            "drawer_persistent",
            MinecraftOverlayLocation::Start,
            MinecraftDrawerMode::Persistent,
        ),
        (
            "drawer_permanent",
            MinecraftOverlayLocation::End,
            MinecraftDrawerMode::Permanent,
        ),
    ] {
        let content = preview.clone();
        let body = preview.clone();
        ui.key(label, |ui| {
            ui.text(preview.text(label)).font_size(17.0);
            ui.drawer()
                .bind_open(&open)
                .viewport((width, 150.0))
                .mode(mode)
                .location(location)
                .collapse_below(0.0)
                .drawer_size((width * 0.56).clamp(52.0, 148.0))
                .title(preview.text("navigation"))
                .base(move |ui| {
                    ui.text(body.text("home")).height(70.0);
                })
                .content(move |ui| {
                    ui.text(content.text("scroll_one"));
                });
        });
    }
}
