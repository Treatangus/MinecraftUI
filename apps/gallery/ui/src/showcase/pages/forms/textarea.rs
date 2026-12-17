//! 多行文本输入。

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTextarea",
    group: Group::Forms,
    icon: "comments-light",
    supports_disabling: true,
    render: textarea,
    properties: &[
        "placeholder",
        "bind_text",
        "rows",
        "max_length",
        "auto_grow",
        "readonly",
        "disabled",
        "font_size",
    ],
    events: &["on_change(FnMut(ValueChange<String>))"],
    dsl: r#"
ui.minecraft_textarea("notes")
    .placeholder("World notes")
    .rows(3)
    .max_length(120)
    .auto_grow(true);
"#,
};

fn textarea(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_textarea("notes")
        .rows(3)
        .max_length(120)
        .auto_grow(true)
        .placeholder(preview.text("notes"))
        .disabled(preview.disabled());
    ui.minecraft_textarea("fixed")
        .rows(2)
        .placeholder(preview.text("textarea_fixed"))
        .disabled(preview.disabled());
    ui.minecraft_textarea("readonly")
        .rows(2)
        .placeholder(preview.text("state_readonly"))
        .readonly(true)
        .disabled(preview.disabled());
    ui.minecraft_textarea("disabled")
        .rows(2)
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    let current = preview.clone();
    ui.minecraft_form_field("invalid")
        .label(preview.text("validation_example"))
        .error(preview.text("description_required"))
        .content(move |ui| {
            ui.minecraft_textarea("description")
                .rows(2)
                .placeholder(current.text("notes"))
                .disabled(current.disabled());
        });
}
