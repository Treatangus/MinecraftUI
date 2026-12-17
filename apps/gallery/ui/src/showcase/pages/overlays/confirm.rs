//! 确认框和确认反馈示例。

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftConfirm",
    group: Group::Overlays,
    icon: "locked",
    supports_disabling: false,
    render: confirm_demo,
    properties: &[
        "title",
        "confirm_text",
        "cancel_text",
        "danger",
        "stack_actions",
        "elevation",
        "show_close",
        "base",
        "content",
        "surface_size",
    ],
    events: &[
        "on_confirm(FnMut())",
        "on_cancel(FnMut())",
        "on_close(FnMut())",
    ],
    dsl: r#"
ui.minecraft_confirm("delete", Signal::new(false), (700.0, 500.0))
    .title("Delete world?")
    .confirm_text("Delete")
    .danger(true)
    .on_confirm(|| { /* Delete world */ });
"#,
};

fn confirm_demo(ui: &mut Ui, preview: &Preview) {
    for (label, adaptive) in [("show_confirm", false), ("confirm_adaptive", true)] {
        let open = preview.feedback.confirm.clone();
        let reset = preview.feedback.confirmed.clone();
        let mode = preview.feedback.confirm_adaptive.clone();
        ui.minecraft_button(label)
            .text(preview.text(label))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                reset.set(false);
                mode.set(adaptive);
                open.set(true);
            });
    }
    let confirmed = preview.feedback.confirmed.clone();
    let message = preview.text("state_success");
    ui.minecraft_text("result").text(Binding::derive(move || {
        if confirmed.get() {
            message.get()
        } else {
            String::new()
        }
    }));
}
