//! 栅格行及对齐方式的示例。

use minecraftui::{MinecraftCol, MinecraftGridJustify, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftRow",
    group: Group::Layout,
    icon: "structure",
    supports_disabling: false,
    render: row,
    properties: &[
        "col",
        "available_width",
        "dense",
        "no_gutters",
        "justify",
        "justify_at",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_row("world_grid")
    .no_gutters(true)
    .col("forest", MinecraftCol::new().cols(6), |ui| {
        ui.minecraft_text("name").text("Forest");
    })
    .col("desert", MinecraftCol::new().cols(6), |ui| {
        ui.minecraft_text("name").text("Desert");
    });
"#,
};

fn row(ui: &mut Ui, preview: &Preview) {
    let width = (preview.example_width() - 30.0).max(0.0);
    let (left, right) = (preview.clone(), preview.clone());
    ui.minecraft_row("balanced")
        .dense(true)
        .available_width(width)
        .justify(MinecraftGridJustify::Center)
        .col("left", MinecraftCol::new().cols(5), move |ui| {
            ui.minecraft_button("one")
                .text(left.text("scroll_one"))
                .disabled(left.disabled());
        })
        .col("right", MinecraftCol::new().cols(5), move |ui| {
            ui.minecraft_button("two")
                .text(right.text("scroll_two"))
                .disabled(right.disabled());
        });
}
