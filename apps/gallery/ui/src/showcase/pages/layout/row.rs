//! 栅格行及对齐方式的示例。

use minecraftui::{
    CrossAxisAlignment, Length, MainAxisAlignment, MinecraftCol, MinecraftGridJustify, Ui,
};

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
        "viewport_width",
        "content",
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
    ui.row("levels")
        .justify(MainAxisAlignment::SpaceBetween)
        .align(CrossAxisAlignment::Center)
        .gap(8.0)
        .content(|ui| {
            ui.minecraft_text("channel")
                .text(preview.text("settings_master"));
            ui.minecraft_text("level").text("50%");
        });
    ui.row("split")
        .gap(8.0)
        .wrap(true)
        .align(CrossAxisAlignment::Center)
        .content(|ui| {
            ui.minecraft_text("fixed")
                .width(Length::Percent(35.0))
                .wrap(true)
                .text(preview.text("settings_music"));
            ui.minecraft_slider("flex")
                .min_size(148.0, 44.0)
                .width(Length::Fill)
                .bind_value(preview.volume.clone());
        });
    let (left, right) = (preview.clone(), preview.clone());
    ui.minecraft_row("balanced")
        .dense(true)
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
