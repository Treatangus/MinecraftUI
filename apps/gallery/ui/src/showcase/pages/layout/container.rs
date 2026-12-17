//! 适应视口宽度和固定最大尺寸的容器示例。

use minecraftui::{CrossAxisAlignment, Length, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftContainer",
    group: Group::Layout,
    icon: "cube",
    supports_disabling: false,
    render: container,
    properties: &["fluid", "viewport_width", "gap", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_container("layout")
    .fluid(true)
    .gap(8.0)
    .content(|ui| { ui.minecraft_text("world").text("Forest"); });
"#,
};

fn container(ui: &mut Ui, preview: &Preview) {
    let width = preview.example_width();
    let content = preview.clone();
    ui.minecraft_container("fluid")
        .fluid(true)
        .viewport_width(width)
        .gap(8.0)
        .content(move |ui| {
            ui.minecraft_button("example")
                .text(content.text("scroll_one"))
                .disabled(content.disabled());
            ui.minecraft_button("second")
                .text(content.text("scroll_two"))
                .disabled(content.disabled());
        });
    let content = preview.clone();
    ui.column("centered")
        .align(CrossAxisAlignment::Center)
        .content(|ui| {
            ui.minecraft_container("bounded")
                .width(Length::Percent(80.0))
                .fluid(false)
                .viewport_width(width)
                .max_size(320.0, 240.0)
                .gap(8.0)
                .content(move |ui| {
                    ui.minecraft_text("description")
                        .text(content.text("layout_region_details"))
                        .wrap(true);
                    ui.minecraft_button("bounded")
                        .text(content.text("scroll_three"));
                });
        });
}
