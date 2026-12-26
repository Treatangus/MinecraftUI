/*! 挂载全屏加载遮罩的演示入口。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::open_demo;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLoadingMask",
    group: Group::Feedback,
    icon: "stop",
    supports_disabling: false,
    render: loading_mask_demo,
    properties: &[
        "bind_open",
        "viewport",
        "scrim_opacity",
        "cancel_action",
        "text",
        "animated",
        "base",
    ],
    events: &[],
    example: sample!(feedback::loading_mask),
};

fn loading_mask_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_timed_loading", &preview.feedback.mask);
}
