/*! 不同分页按钮组合。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 分页器页的页码和导航事件。 */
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
    example: sample!(navigation::pagination),
};

/** 演示不同的页码与翻页按钮组合。 */
fn pagination(ui: &mut Ui, preview: &Preview) {
    let width = (preview.example_width() - 30.0).max(0.0);
    ui.pagination()
        .length(12)
        .total_visible(3)
        .show_first_last(true)
        .available_width(width)
        .disabled(preview.disabled());
    let last_page = ui.state(5);
    ui.pagination()
        .length(5)
        .bind_page(last_page)
        .available_width(width)
        .disabled(true);
}
