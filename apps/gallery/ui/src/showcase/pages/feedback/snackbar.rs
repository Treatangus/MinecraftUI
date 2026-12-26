/*! 消息条的位置、样式和关闭操作示例。 */

use minecraftui::{MinecraftSnackbarLocation, MinecraftSnackbarVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSnackbar",
    group: Group::Feedback,
    icon: "paste",
    supports_disabling: false,
    render: snackbar,
    properties: &[
        "bind_open",
        "closable",
        "timeout",
        "location",
        "variant",
        "elevation",
        "action",
    ],
    events: &[
        "on_close(FnMut())",
        "on_result(FnMut(MinecraftSnackbarCloseReason))",
    ],
    example: sample!(feedback::snackbar),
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
        ui.key(id, |ui| {
            let open = ui.state(false);
            let show = open.clone();
            ui.button(preview.text(id))
                .disabled(preview.disabled())
                .on_activate(move |_| {
                    show.set(true);
                });
            ui.snackbar(preview.text(id))
                .bind_open(&open)
                .variant(variant)
                .closable(true)
                .location(location)
                .timeout(3000);
        });
    }
}
