/*! 骨架屏的尺寸和动画示例。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::animation_toggle::animation_toggle;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSkeleton",
    group: Group::Feedback,
    icon: "cylinder",
    supports_disabling: false,
    render: skeleton,
    properties: &["width", "height", "animated"],
    events: &[],
    example: sample!(feedback::skeleton),
};

fn skeleton(ui: &mut Ui, preview: &Preview) {
    let animated = animation_toggle(ui, preview);
    ui.skeleton().height(34.0).animated(animated.clone());
    ui.skeleton()
        .width((preview.example_width() - 34.0).max(0.0) * 0.6)
        .height(18.0)
        .animated(animated);
}
