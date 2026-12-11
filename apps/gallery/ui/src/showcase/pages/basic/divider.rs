//! 水平和垂直分隔线示例。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDivider",
    group: Group::Basic,
    icon: "move",
    supports_disabling: true,
    render: divider,
    properties: &["vertical", "decorative", "color", "disabled"],
    events: &[],
    dsl: r#"
ui.minecraft_divider("section_rule")
    .decorative(true)
    .color(0xff737476);
"#,
};

fn divider(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_text("before").text(preview.text("scroll_one"));
    ui.minecraft_divider("horizontal")
        .decorative(true)
        .disabled(preview.disabled());
    ui.row("columns").gap(8.0).content(|ui| {
        ui.minecraft_text("left").text(preview.text("scroll_two"));
        ui.minecraft_divider("vertical")
            .vertical(true)
            .height(26.0)
            .width(2.0)
            .color(0xff82bf68)
            .disabled(preview.disabled());
        ui.minecraft_text("right")
            .text(preview.text("scroll_three"));
    });
}
