/*! 全局浮动消息队列示例。 */

use minecraftui::{MinecraftSnackbarVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 全局浮动消息队列页的配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftPopHost",
    group: Group::Feedback,
    icon: "party-invite-white",
    supports_disabling: false,
    render: pop_host,
    properties: &[
        "max_visible",
        "duplicate_policy",
        "surface_width",
        "elevation",
        "MinecraftPopQueue.show",
        "MinecraftPopQueue.dismiss",
    ],
    events: &[],
    example: sample!(feedback::pop_host),
};

/** 向全局队列加入不同类型的消息。 */
fn pop_host(ui: &mut Ui, preview: &Preview) {
    for (key, variant) in [
        ("state_info", MinecraftSnackbarVariant::Info),
        ("state_success", MinecraftSnackbarVariant::Success),
        ("state_warning", MinecraftSnackbarVariant::Warning),
        ("state_error", MinecraftSnackbarVariant::Error),
    ] {
        let pop = preview.pop.clone();
        let text = preview.text(key);
        ui.key(format!("button:{}", key), |ui| {
            ui.button(text.clone())
                .disabled(preview.disabled())
                .on_activate(move |_| {
                    pop.show(text.get(), 3000, variant);
                });
        });
    }
}
