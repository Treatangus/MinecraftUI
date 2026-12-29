/*! 应用背景及内容的示例。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 应用容器页的背景和内容属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftApp",
    group: Group::Layout,
    icon: "ender-eye",
    supports_disabling: false,
    render: app,
    properties: &["background", "gap", "content"],
    events: &[],
    example: sample!(layout::app),
};

/** 展示应用背景与内层内容的组合。 */
fn app(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.app()
        .padding(10.0)
        .background(0xff28282a)
        .gap(6.0)
        .content(move |ui| {
            ui.text(content.text("modal_title")).font_size(20.0);
            ui.text(content.text("banner"));
        });
    let content = preview.clone();
    ui.app()
        .padding(10.0)
        .background(0xff31572a)
        .content(move |ui| {
            ui.text(content.text("welcome_overworld"));
        });
}
