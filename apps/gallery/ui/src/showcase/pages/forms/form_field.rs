//! 表单字段说明、反馈与内容插槽。

use minecraftui::{Signal, Ui};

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
    dsl: r#"
ui.minecraft_form_field("world_name")
    .name("name")
    .label("World name")
    .required(true)
    .hint("Enter a unique name")
    .content(|ui| { ui.minecraft_text_field("input"); });
"#,
};

fn form_field(ui: &mut Ui, preview: &Preview) {
    let config = preview.clone();
    ui.minecraft_form_field("labeled")
        .label(preview.text("world_one"))
        .description(preview.text("banner"))
        .hint(preview.text("valid_name"))
        .required(true)
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.minecraft_text_field("editor")
                .placeholder(config.text("text_field"))
                .disabled(config.disabled());
        });
    let config = preview.clone();
    ui.minecraft_form_field("invalid")
        .label(preview.text("world_two"))
        .error(preview.text("required_name"))
        .required(true)
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.minecraft_text_field("editor")
                .placeholder(config.text("text_field"))
                .disabled(config.disabled());
        });
    let config = preview.clone();
    ui.minecraft_form_field("success")
        .label(preview.text("state_success"))
        .success(preview.text("name_available"))
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.minecraft_text_field("editor")
                .bind_text(Signal::new("Steve".into()))
                .disabled(config.disabled());
        });
}
