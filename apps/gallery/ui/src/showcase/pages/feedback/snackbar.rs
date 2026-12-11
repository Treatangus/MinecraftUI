//! 消息条的位置、样式和关闭操作示例。

use minecraftui::{MinecraftSnackbarLocation, MinecraftSnackbarVariant, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSnackbar",
    group: Group::Feedback,
    icon: "paste",
    supports_disabling: false,
    render: snackbar,
    properties: &["timeout", "location", "variant", "elevation", "action"],
    events: &["on_close(FnMut())"],
    dsl: r#"
ui.minecraft_snackbar("saved", Signal::new(true), "World saved")
    .variant(MinecraftSnackbarVariant::Success)
    .timeout(3000)
    .action("Undo", || { /* Undo change */ });
"#,
};

fn snackbar(ui: &mut Ui, preview: &Preview) {
    for (id, location, variant) in [
        (
            "state_info",
            MinecraftSnackbarLocation::Bottom,
            MinecraftSnackbarVariant::Info,
        ),
        (
            "state_success",
            MinecraftSnackbarLocation::Bottom,
            MinecraftSnackbarVariant::Success,
        ),
        (
            "state_warning",
            MinecraftSnackbarLocation::Top,
            MinecraftSnackbarVariant::Warning,
        ),
        (
            "state_error",
            MinecraftSnackbarLocation::Top,
            MinecraftSnackbarVariant::Error,
        ),
    ] {
        let open = Signal::new(false);
        let show = open.clone();
        ui.minecraft_button(id)
            .text(preview.text(id))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                show.set(true);
            });
        ui.minecraft_snackbar(format!("notice_{id}"), open, preview.text(id))
            .variant(variant)
            .action(preview.text("close"), || {})
            .location(location)
            .timeout(3000);
    }
}
