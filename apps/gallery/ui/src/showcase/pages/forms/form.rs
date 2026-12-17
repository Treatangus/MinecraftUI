//! 表单绑定、校验和提交。

use minecraftui::{MinecraftButtonStyle, MinecraftFormHandle, Signal, Ui};

use crate::locales::messages;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftForm",
    group: Group::Forms,
    icon: "clipboard",
    supports_disabling: true,
    render: form,
    properties: &[
        "bind",
        "field",
        "validate_on",
        "fast_fail",
        "content",
        "actions",
        "disabled",
    ],
    events: &["on_submit(FnMut(MinecraftFormResult))"],
    dsl: r#"
let name = Signal::new(String::new());
let field = name.clone();
ui.minecraft_form("world")
    .validate_on(MinecraftValidateOn::Submit)
    .field("name", name, String::new(), |value| {
        value.is_empty().then(|| "Enter a name".to_owned())
    })
    .content(move |ui| {
        ui.minecraft_text_field("name").bind_text(field.clone());
    })
    .actions(|form, ui| {
        ui.minecraft_button("submit").text("Submit").on_activate(move |_| {
            form.submit();
        });
    });
"#,
};

fn form(ui: &mut Ui, preview: &Preview) {
    let name = Signal::new(String::new());
    let locale = preview.locale.clone();
    let disabled = preview.disabled();
    let config = preview.clone();
    ui.minecraft_form("world_form")
        .bind(MinecraftFormHandle::default())
        .field("name", name.clone(), String::new(), move |value| {
            value
                .trim()
                .is_empty()
                .then(|| messages().message(locale.get(), "required_name").to_owned())
        })
        .disabled(disabled.clone())
        .content(move |ui| {
            let name = name.clone();
            let field = config.clone();
            ui.minecraft_form_field("name")
                .name("name")
                .label(config.text("world_one"))
                .hint(config.text("valid_name"))
                .required(true)
                .disabled(disabled.clone())
                .content(move |ui| {
                    ui.minecraft_text_field("editor")
                        .placeholder(field.text("text_field"))
                        .bind_text(name.clone())
                        .disabled(field.disabled());
                });
        })
        .actions({
            let preview = preview.clone();
            move |actions, ui| {
                let submit = actions.clone();
                ui.minecraft_button("submit")
                    .text(preview.text("submit"))
                    .style(MinecraftButtonStyle::Green)
                    .disabled(actions.disabled())
                    .on_activate(move |_| {
                        submit.submit();
                    });
                ui.minecraft_button("reset")
                    .text(preview.text("reset_preview"))
                    .disabled(actions.disabled())
                    .on_activate(move |_| actions.reset());
            }
        });
}
