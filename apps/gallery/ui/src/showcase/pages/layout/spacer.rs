/*! 垂直间隔的示例。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 弹性留白页的尺寸属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSpacer",
    group: Group::Layout,
    icon: "transform",
    supports_disabling: false,
    render: spacer,
    properties: &["height", "gap", "content"],
    events: &[],
    example: sample!(layout::spacer),
};

/** 展示纵向排列内容之间的空间分配。 */
fn spacer(ui: &mut Ui, preview: &Preview) {
    ui.text(preview.text("scroll_one"));
    ui.spacer().height(12.0);
    ui.text(preview.text("scroll_two"));
    ui.spacer().height(32.0);
    ui.text(preview.text("scroll_three"));
}
