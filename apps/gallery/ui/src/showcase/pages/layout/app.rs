//! 应用背景及内容的示例。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftApp",
    group: Group::Layout,
    icon: "ender-eye",
    supports_disabling: false,
    render: app,
    properties: &["background", "gap", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_app("game")
    .background(0xff242425_u32)
    .content(|ui| { ui.minecraft_text("screen").text("Worlds"); });
"#,
};

fn app(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_app("surface")
        .padding(10.0)
        .background(0xff28282a)
        .gap(6.0)
        .content(move |ui| {
            ui.minecraft_text("title")
                .text(content.text("modal_title"))
                .font_size(20.0);
            ui.minecraft_text("description")
                .text(content.text("banner"));
        });
    let content = preview.clone();
    ui.minecraft_app("custom")
        .padding(10.0)
        .background(0xff31572a)
        .content(move |ui| {
            ui.minecraft_text("title")
                .text(content.text("welcome_overworld"));
        });
}
