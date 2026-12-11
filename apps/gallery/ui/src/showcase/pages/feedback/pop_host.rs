//! 全局浮动消息队列示例。

use minecraftui::{MinecraftSnackbarVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftPopHost",
    group: Group::Feedback,
    icon: "party-invite-white",
    supports_disabling: false,
    render: pop_host,
    properties: &["surface_width", "elevation", "queue.show", "queue.dismiss"],
    events: &[],
    dsl: r#"
let queue = MinecraftPopQueue::default();
ui.minecraft_pop_host("messages", queue.clone())
    .surface_width(300.0);
queue.show("World saved", 2200, MinecraftSnackbarVariant::Success);
"#,
};

fn pop_host(ui: &mut Ui, preview: &Preview) {
    for (key, variant) in [
        ("state_info", MinecraftSnackbarVariant::Info),
        ("state_success", MinecraftSnackbarVariant::Success),
        ("state_warning", MinecraftSnackbarVariant::Warning),
        ("state_error", MinecraftSnackbarVariant::Error),
    ] {
        let pop = preview.pop.clone();
        let text = preview.text(key);
        ui.minecraft_button(key)
            .text(text.clone())
            .disabled(preview.disabled())
            .on_activate(move |_| {
                pop.show(text.get(), 3000, variant);
            });
    }
}
