//! 不同分页按钮组合。

use minecraftui::{Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftPagination",
    group: Group::Navigation,
    icon: "chevron-left",
    supports_disabling: true,
    render: pagination,
    properties: &[
        "length",
        "total_visible",
        "show_first_last",
        "bind_page",
        "disabled",
        "rtl",
        "available_width",
    ],
    events: &["on_change(FnMut(ValueChange<usize>))"],
    dsl: r#"
ui.minecraft_pagination("pages")
    .length(12)
    .total_visible(5)
    .show_first_last(true)
    .bind_page(Signal::new(1_usize));
"#,
};

fn pagination(ui: &mut Ui, preview: &Preview) {
    let width = (preview.example_width() - 30.0).max(0.0);
    ui.minecraft_pagination("pages")
        .length(12)
        .total_visible(3)
        .bind_page(Signal::new(1))
        .show_first_last(true)
        .available_width(width)
        .disabled(preview.disabled());
    ui.minecraft_pagination("disabled")
        .length(5)
        .bind_page(Signal::new(5))
        .available_width(width)
        .disabled(true);
}
