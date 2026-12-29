/*! 栅格行及对齐方式的示例。 */

use minecraftui::{
    CrossAxisAlignment, Length, MainAxisAlignment, MinecraftGridColumn, MinecraftGridJustify, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 栅格行页的对齐与间距配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftGridRow",
    group: Group::Layout,
    icon: "structure",
    supports_disabling: false,
    render: row,
    properties: &[
        "column",
        "available_width",
        "viewport_width",
        "content",
        "dense",
        "no_gutters",
        "justify",
        "justify_at",
    ],
    events: &[],
    example: sample!(layout::grid_row),
};

/** 比较栅格行内各列的对齐方式。 */
fn row(ui: &mut Ui, preview: &Preview) {
    ui.row()
        .justify(MainAxisAlignment::SpaceBetween)
        .align(CrossAxisAlignment::Center)
        .gap(8.0)
        .content(|ui| {
            ui.text(preview.text("settings_master"));
            ui.text("50%");
        });
    ui.row()
        .gap(8.0)
        .wrap(true)
        .align(CrossAxisAlignment::Center)
        .content(|ui| {
            ui.text(preview.text("settings_music"))
                .width(Length::Percent(35.0))
                .wrap(true);
            ui.slider()
                .min_size(148.0, 44.0)
                .width(Length::Fill)
                .bind_value(&preview.volume);
        });
    let (left, right) = (preview.clone(), preview.clone());
    ui.grid_row()
        .dense(true)
        .justify(MinecraftGridJustify::Center)
        .column(MinecraftGridColumn::new().cols(5), move |ui| {
            ui.button(left.text("scroll_one")).disabled(left.disabled());
        })
        .column(MinecraftGridColumn::new().cols(5), move |ui| {
            ui.button(right.text("scroll_two"))
                .disabled(right.disabled());
        });
}
