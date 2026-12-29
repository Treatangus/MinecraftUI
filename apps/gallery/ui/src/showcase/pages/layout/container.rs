/*! 适应视口宽度和固定最大尺寸的容器示例。 */

use minecraftui::{CrossAxisAlignment, Length, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 容器页的尺寸约束属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftContainer",
    group: Group::Layout,
    icon: "cube",
    supports_disabling: false,
    render: container,
    properties: &["fluid", "viewport_width", "gap", "content"],
    events: &[],
    example: sample!(layout::container),
};

/** 对比自适应容器与固定最大宽度的容器。 */
fn container(ui: &mut Ui, preview: &Preview) {
    let width = preview.example_width();
    let content = preview.clone();
    ui.container()
        .fluid(true)
        .viewport_width(width)
        .gap(8.0)
        .content(move |ui| {
            ui.button(content.text("scroll_one"))
                .test_tag("example")
                .disabled(content.disabled());
            ui.button(content.text("scroll_two"))
                .disabled(content.disabled());
        });
    let content = preview.clone();
    ui.column().align(CrossAxisAlignment::Center).content(|ui| {
        ui.container()
            .width(Length::Percent(80.0))
            .fluid(false)
            .viewport_width(width)
            .max_size(320.0, 240.0)
            .gap(8.0)
            .content(move |ui| {
                ui.text(content.text("layout_region_details")).wrap(true);
                ui.button(content.text("scroll_three"));
            });
    });
}
