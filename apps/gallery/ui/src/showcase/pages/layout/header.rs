//! 带左右按钮的标题栏示例。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftHeader",
    group: Group::Layout,
    icon: "envelope",
    supports_disabling: false,
    render: header,
    properties: &["title", "side_width", "title_content", "left", "right"],
    events: &[],
    dsl: r#"
ui.minecraft_header("world_header")
    .title("World settings")
    .side_width(48.0)
    .left(|ui| { ui.minecraft_appbar_icon("back").icon("chevron-left"); });
"#,
};

fn header(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_header("header")
        .title(preview.text("modal_title"))
        .side_width(44.0)
        .left(move |ui| {
            ui.minecraft_appbar_icon("back")
                .icon("home")
                .disabled(content.disabled());
        })
        .right(|ui| {
            ui.minecraft_appbar_icon("close")
                .icon("close")
                .disabled(true);
        });
}
