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
    let open = preview.feedback.confirm.clone();
    let (reset, confirmed) = (
        preview.feedback.confirmed.clone(),
        preview.feedback.confirmed.clone(),
    );
    ui.minecraft_button("open")
        .text(preview.text("show_confirm"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            reset.set(false);
            open.set(true);
        });
    let message = preview.text("state_success");
    ui.minecraft_text("result").text(Binding::derive(move || {
        if confirmed.get() {
            message.get()
        } else {
            String::new()
        }
    }));
}
