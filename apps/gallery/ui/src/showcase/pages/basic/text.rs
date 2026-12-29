/*! 文字的字号、颜色和禁用状态示例。 */

use minecraftui::{TextSpan, Typography, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 文字页的样式与内容属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftText",
    group: Group::Basic,
    icon: "edit",
    supports_disabling: true,
    render: text,
    properties: &[
        "text",
        "font_size",
        "color",
        "disabled",
        "wrap",
        "max_lines",
        "overflow",
        "text_align",
        "font_weight",
        "typography",
        "font_family",
    ],
    events: &[],
    example: sample!(basic::text),
};

/** 展示字号、配色和禁用状态对文本的影响。 */
fn text(ui: &mut Ui, preview: &Preview) {
    ui.text(preview.text("preview_title"))
        .typography(Typography::Heading)
        .font_size(24.0)
        .disabled(preview.disabled());
    ui.text(preview.text("banner"))
        .wrap(true)
        .font_size(14.0)
        .color(0xffa5e78d)
        .disabled(preview.disabled());
    ui.text(preview.text("state_disabled")).disabled(true);
    ui.rich_text([
        TextSpan::new("Ore UI  ").bold(true).color(0xffa5e78d),
        TextSpan::new("ABC  ").underline(true),
        TextSpan::new("123").italic(true),
    ])
    .disabled(preview.disabled());
    let filename = "Forest-Paths-Resource-Pack-High-Resolution-0.4.0.zip";
    ui.text(filename)
        .max_width(crate::dimensions::WIDTH_LARGE)
        .max_lines(1)
        .overflow(minecraftui::TextOverflow::MiddleEllipsis)
        .tooltip(filename);
}
