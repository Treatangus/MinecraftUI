/*! 确认框和确认反馈示例。 */

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 确认框页的确认和取消事件。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftConfirm",
    group: Group::Overlays,
    icon: "locked",
    supports_disabling: false,
    render: confirm_demo,
    properties: &[
        "title",
        "bind_open",
        "confirm_text",
        "cancel_text",
        "danger",
        "stack_actions",
        "elevation",
        "show_close_button",
        "base",
        "content",
        "surface_size",
    ],
    events: &[
        "on_close_request(FnMut(MinecraftDialogCloseReason) -> bool)",
        "on_closed(FnMut(MinecraftDialogCloseReason))",
        "on_confirm(FnMut())",
        "on_cancel(FnMut())",
        "on_close(FnMut())",
    ],
    example: sample!(overlays::confirm),
};

/** 提供触发确认框及查看反馈的入口。 */
fn confirm_demo(ui: &mut Ui, preview: &Preview) {
    for (label, adaptive) in [("show_confirm", false), ("confirm_adaptive", true)] {
        let open = preview.feedback.confirm.clone();
        let reset = preview.feedback.confirmed.clone();
        let mode = preview.feedback.confirm_adaptive.clone();
        ui.key(format!("button:{}", label), |ui| {
            ui.button(preview.text(label))
                .disabled(preview.disabled())
                .on_activate(move |_| {
                    reset.set(false);
                    mode.set(adaptive);
                    open.set(true);
                });
        });
    }
    let confirmed = preview.feedback.confirmed.clone();
    let message = preview.text("state_success");
    ui.text(Binding::derive(move || {
        if confirmed.get() {
            message.get()
        } else {
            String::new()
        }
    }));
}
