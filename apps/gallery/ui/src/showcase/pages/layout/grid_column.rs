/*! 栅格列和响应式断点的示例。 */

use minecraftui::{MinecraftGridBreakpoint, MinecraftGridColumn, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 栅格列页的跨列与断点属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftGridColumn",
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
        "order",
        "gap",
        "equal_width_at",
    ],
    events: &[],
    example: sample!(layout::grid_column),
};

/** 演示不同宽度下的栅格列分配。 */
fn column(ui: &mut Ui, preview: &Preview) {
    let mut responsive = ui.grid_row().dense(true);
    for key in ["scroll_one", "scroll_two", "scroll_three", "scroll_four"] {
        let text = preview.text(key);
        responsive = responsive.column(
            MinecraftGridColumn::new()
                .cols(12)
                .cols_at(MinecraftGridBreakpoint::Sm, 6)
                .cols_at(MinecraftGridBreakpoint::Md, 3),
            move |ui| {
                ui.button(text.clone());
            },
        );
    }
    let (left, right) = (preview.clone(), preview.clone());
    ui.grid_row()
        .no_gutters(true)
        .column(
            MinecraftGridColumn::new()
                .cols(4)
                .cols_at(MinecraftGridBreakpoint::Sm, 3),
            move |ui| {
                ui.button(left.text("scroll_one")).disabled(left.disabled());
            },
        )
        .column(
            MinecraftGridColumn::new()
                .cols(7)
                .offset(1)
                .cols_at(MinecraftGridBreakpoint::Sm, 8),
            move |ui| {
                ui.button(right.text("scroll_two"))
                    .disabled(right.disabled());
            },
        );
}
