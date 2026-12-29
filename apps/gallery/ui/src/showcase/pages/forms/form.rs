/*! 表单绑定、校验和提交。 */

use minecraftui::{MinecraftButtonVariant, MinecraftFormHandle, Ui};

use crate::locales::messages;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 表单页的数据绑定和提交事件。 */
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
    example: sample!(forms::form),
};

/** 演示表单绑定、校验和提交过程。 */
fn form(ui: &mut Ui, preview: &Preview) {
    let name = ui.state(String::new());
    let locale = preview.locale.clone();
    let disabled = preview.disabled();
    let config = preview.clone();
    ui.form()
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
            ui.form_field()
                .name("name")
                .label(config.text("world_one"))
                .hint(config.text("valid_name"))
                .required(true)
                .disabled(disabled.clone())
                .content(move |ui| {
                    ui.text_field()
                        .placeholder(field.text("text_field"))
                        .bind_text(&name)
                        .disabled(field.disabled());
                });
        })
        .actions({
            let preview = preview.clone();
            move |actions, ui| {
                let submit = actions.clone();
                ui.button(preview.text("submit"))
                    .variant(MinecraftButtonVariant::Primary)
                    .disabled(actions.disabled())
                    .on_activate(move |_| {
                        submit.submit();
                    });
                ui.button(preview.text("reset_preview"))
                    .disabled(actions.disabled())
                    .on_activate(move |_| actions.reset());
            }
        });
}
