//! 临时、持久和常驻抽屉示例。

use minecraftui::{MinecraftDrawerMode, MinecraftOverlayLocation, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::open_demo;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDrawer",
    group: Group::Layout,
    icon: "exit",
    supports_disabling: false,
    render: drawer_demo,
    properties: &[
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
    dsl: r#"
ui.minecraft_drawer("nav", Signal::new(false), (700.0, 500.0))
    .mode(MinecraftDrawerMode::Temporary)
    .location(MinecraftOverlayLocation::Start)
    .drawer_size(240.0)
    .content(|ui| { ui.minecraft_text("nav_title").text("Worlds"); });
"#,
};

fn drawer_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_drawer", &preview.feedback.drawer);
    let open = Signal::new(true);
    let toggle = open.clone();
    ui.minecraft_button("toggle_persistent")
        .text(preview.text("drawer_toggle"))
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
        ui.minecraft_text(label)
            .text(preview.text(label))
            .font_size(17.0);
        ui.minecraft_drawer(format!("sample_{label}"), open.clone(), (width, 150.0))
            .mode(mode)
            .location(location)
            .collapse_below(0.0)
            .drawer_size((width * 0.56).clamp(52.0, 148.0))
            .title(preview.text("navigation"))
            .base(move |ui| {
                ui.minecraft_text("page")
                    .height(70.0)
                    .text(body.text("home"));
            })
            .content(move |ui| {
                ui.minecraft_text("label").text(content.text("scroll_one"));
            });
    }
}
