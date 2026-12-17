//! 文字的字号、颜色和禁用状态示例。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftText",
    group: Group::Basic,
    icon: "edit",
    supports_disabling: true,
    render: text,
    properties: &["text", "font_size", "color", "disabled", "wrap"],
    events: &[],
    dsl: r#"
ui.minecraft_text("title")
    .text("World settings")
    .font_size(22.0)
    .color(0xffffffff);
"#,
};

fn text(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_text("title")
        .text(preview.text("preview_title"))
        .font_size(24.0)
        .disabled(preview.disabled());
    ui.minecraft_text("caption")
        .text(preview.text("banner"))
        .wrap(true)
        .font_size(14.0)
        .color(0xffa5e78d)
        .disabled(preview.disabled());
    ui.minecraft_text("disabled")
        .text(preview.text("state_disabled"))
        .disabled(true);
}
