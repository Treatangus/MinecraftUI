//! 垂直间隔的示例。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSpacer",
    group: Group::Layout,
    icon: "transform",
    supports_disabling: false,
    render: spacer,
    properties: &["height", "gap", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_text("upper").text("General");
ui.minecraft_spacer("space").height(24.0);
ui.minecraft_text("lower").text("Advanced");
"#,
};

fn spacer(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_text("above").text(preview.text("scroll_one"));
    ui.minecraft_spacer("small").height(12.0);
    ui.minecraft_text("middle").text(preview.text("scroll_two"));
    ui.minecraft_spacer("large").height(32.0);
    ui.minecraft_text("below")
        .text(preview.text("scroll_three"));
}
