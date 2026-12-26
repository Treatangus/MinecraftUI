/*! 表单字段说明、反馈与内容区域。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftFormField",
    group: Group::Forms,
    icon: "information",
    supports_disabling: true,
    render: form_field,
    properties: &[
        "name",
        "label",
        "description",
        "hint",
        "error",
        "success",
        "required",
        "content",
        "disabled",
    ],
    events: &[],
    example: sample!(forms::form_field),
};

fn form_field(ui: &mut Ui, preview: &Preview) {
    let config = preview.clone();
    ui.form_field()
        .label(preview.text("world_one"))
        .description(preview.text("banner"))
        .hint(preview.text("valid_name"))
        .required(true)
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.text_field()
                .placeholder(config.text("text_field"))
                .disabled(config.disabled());
        });
    let config = preview.clone();
    ui.form_field()
        .label(preview.text("world_two"))
        .error(preview.text("required_name"))
        .required(true)
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.text_field()
                .placeholder(config.text("text_field"))
                .disabled(config.disabled());
        });
    let config = preview.clone();
    ui.form_field()
        .label(preview.text("state_success"))
        .success(preview.text("name_available"))
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.text_field()
                .default_text("Steve")
                .disabled(config.disabled());
        });
}
