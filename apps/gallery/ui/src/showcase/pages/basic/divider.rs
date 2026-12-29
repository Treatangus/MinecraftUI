/*! 水平和垂直分隔线示例。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 分隔线页的属性和预览入口。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDivider",
    group: Group::Basic,
    icon: "move",
    supports_disabling: true,
    render: divider,
    properties: &["vertical", "decorative", "color", "disabled"],
    events: &[],
    example: sample!(basic::divider),
};

/** 对比水平与垂直分隔线的布局。 */
fn divider(ui: &mut Ui, preview: &Preview) {
    ui.text(preview.text("scroll_one"));
    ui.divider().decorative(true).disabled(preview.disabled());
    ui.row().gap(8.0).content(|ui| {
        ui.text(preview.text("scroll_two"));
        ui.divider()
            .vertical(true)
            .height(26.0)
            .width(2.0)
            .color(0xff82bf68)
            .disabled(preview.disabled());
        ui.text(preview.text("scroll_three"));
    });
}
