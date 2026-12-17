//! 静态表格的表头、脚注和列宽示例。

use minecraftui::{MinecraftTableAlign, MinecraftTableCell, MinecraftTableRow, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTable",
    group: Group::Data,
    icon: "debug",
    supports_disabling: true,
    render: table,
    properties: &[
        "header_rows",
        "rows",
        "footer_rows",
        "caption",
        "striped",
        "hover",
        "column_widths",
        "disabled",
        "row_height",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_table("resources")
    .header_rows(vec![MinecraftTableRow::new(
        "head", vec![MinecraftTableCell::text("Biome")],
    )])
    .rows(vec![MinecraftTableRow::new(
        "forest", vec![MinecraftTableCell::text("Forest")],
    )])
    .striped(true);
"#,
};

fn table(ui: &mut Ui, preview: &Preview) {
    let text = |key| MinecraftTableCell::text(preview.text(key));
    let headers = || {
        vec![MinecraftTableRow::new(
            "headers",
            vec![text("biome"), text("item_count")],
        )]
    };
    let rows = || {
        vec![
            MinecraftTableRow::new(
                "plains",
                vec![text("scroll_one"), MinecraftTableCell::text("16")],
            ),
            MinecraftTableRow::new(
                "forest",
                vec![text("scroll_two"), MinecraftTableCell::text("32")],
            ),
        ]
    };
    ui.minecraft_table("striped")
        .caption(preview.text("table_caption"))
        .header_rows(headers())
        .rows(rows())
        .striped(true)
        .hover(true)
        .footer_rows(vec![MinecraftTableRow::new(
            "total",
            vec![
                text("table_total"),
                MinecraftTableCell::text("48").align(MinecraftTableAlign::End),
            ],
        )])
        .disabled(preview.disabled());
    ui.minecraft_table("plain")
        .header_rows(headers())
        .rows(rows())
        .row_height(36.0)
        .column_widths(vec![None, Some(105.0)])
        .disabled(preview.disabled());
}
