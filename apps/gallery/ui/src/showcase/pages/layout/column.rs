//! 栅格列和响应式断点的示例。

use minecraftui::{MinecraftCol, MinecraftGridBreakpoint, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCol",
    group: Group::Layout,
    icon: "size",
    supports_disabling: false,
    render: column,
    properties: &[
        "cols",
        "cols_at",
        "offset",
        "offset_at",
        "order_at",
        "content",
    ],
    events: &[],
    dsl: r#"
let col = MinecraftCol::new()
    .cols(12)
    .cols_at(MinecraftGridBreakpoint::Sm, 6);
ui.minecraft_row("grid").col("responsive", col, |ui| {
    ui.minecraft_text("value").text("Half width on larger screens");
});
"#,
};

fn column(ui: &mut Ui, preview: &Preview) {
    let width = (preview.example_width() - 30.0).max(0.0);
    let (left, right) = (preview.clone(), preview.clone());
    ui.minecraft_row("grid")
        .no_gutters(true)
        .available_width(width)
        .col(
            "leading",
            MinecraftCol::new()
                .cols(4)
                .cols_at(MinecraftGridBreakpoint::Sm, 3),
            move |ui| {
                ui.minecraft_button("first")
                    .text(left.text("scroll_one"))
                    .disabled(left.disabled());
            },
        )
        .col(
            "ending",
            MinecraftCol::new()
                .cols(7)
                .offset(1)
                .cols_at(MinecraftGridBreakpoint::Sm, 8),
            move |ui| {
                ui.minecraft_button("second")
                    .text(right.text("scroll_two"))
                    .disabled(right.disabled());
            },
        );
}
