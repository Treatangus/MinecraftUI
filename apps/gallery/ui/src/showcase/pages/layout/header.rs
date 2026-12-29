/*! 带左右按钮的标题栏示例。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 标题栏页的内容区域配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftHeader",
    group: Group::Layout,
    icon: "envelope",
    supports_disabling: false,
    render: header,
    properties: &["title", "side_width", "title_content", "left", "right"],
    events: &[],
    example: sample!(layout::header),
};

/** 展示标题栏左右两侧的操作按钮。 */
fn header(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.header()
        .title(preview.text("modal_title"))
        .side_width(44.0)
        .left(move |ui| {
            ui.app_bar_icon().icon("home").disabled(content.disabled());
        })
        .right(|ui| {
            ui.app_bar_icon().icon("close").disabled(true);
        });
}
