//! 对话框、表单对话框和两种确认布局的演示入口。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::open_demo;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDialog",
    group: Group::Overlays,
    icon: "image",
    supports_disabling: false,
    render: dialog_demo,
    properties: &[
        "title",
        "text",
        "persistent",
        "surface_size",
        "show_close",
        "close_on_overlay",
        "close_on_escape",
        "elevation",
        "title_content",
        "body_padding",
        "body_gap",
        "bind_body_offset",
        "content",
        "action_height",
        "stack_actions",
        "action_padding",
        "footer_divider",
        "footer_bevel",
        "actions",
        "base",
    ],
    events: &["on_dismiss(FnMut())", "on_close(FnMut())"],
    dsl: r#"
let open = Signal::new(false);
ui.minecraft_dialog("edit", open, (700.0, 500.0))
    .title("Rename world")
    .persistent(true)
    .surface_size(340.0, 220.0)
    .body_padding(12.0.into())
    .footer_bevel(true)
    .content(|ui| { ui.minecraft_text_field("name"); })
    .actions(|dialog, ui| {
        let cancel = dialog.clone();
        ui.minecraft_button("cancel").text("Cancel").on_activate(move |_| {
            cancel.close();
        });
        ui.minecraft_button("done").text("Done").on_activate(move |_| {
            dialog.close();
        });
    });
"#,
};

fn dialog_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_modal", &preview.feedback.dialog);
    open_demo(ui, preview, "dialog_audio", &preview.feedback.audio_dialog);
    let settings = preview.feedback.dialog_settings.clone();
    let open = preview.feedback.persistent_dialog.clone();
    ui.minecraft_button("settings")
        .text(preview.text("show_persistent_modal"))
        .on_activate(move |_| {
            settings.restore();
            open.set(true);
        });
    let saved = preview.feedback.dialog_settings.saved.clone();
    let label = preview.text("dialog_settings_saved");
    ui.scope("saved", move |ui| {
        if saved.get().is_some() {
            ui.minecraft_text("result")
                .text(label.clone())
                .font_size(14.0);
        }
    });

    for (label, stacked) in [
        ("dialog_confirm_horizontal", false),
        ("dialog_confirm_stacked", true),
    ] {
        let open = preview.feedback.dialog_confirmation.clone();
        let layout = preview.feedback.dialog_confirmation_stacked.clone();
        let accepted = preview.feedback.dialog_confirmation_accepted.clone();
        ui.minecraft_button(label)
            .text(preview.text(label))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                layout.set(stacked);
                accepted.set(false);
                open.set(true);
            });
    }
    let accepted = preview.feedback.dialog_confirmation_accepted.clone();
    let message = preview.text("dialog_confirm_accepted");
    ui.scope("confirmation_result", move |ui| {
        if accepted.get() {
            ui.minecraft_text("message").text(message.clone());
        }
    });
}
