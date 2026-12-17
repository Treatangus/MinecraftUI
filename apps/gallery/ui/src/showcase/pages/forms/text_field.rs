//! 单行输入与字段校验。

use minecraftui::{Binding, MinecraftTextFilter, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTextField",
    group: Group::Forms,
    icon: "cursor-outline",
    supports_disabling: true,
    render: text_field,
    properties: &[
        "placeholder",
        "bind_text",
        "filter",
        "password",
        "readonly",
        "disabled",
        "font_size",
    ],
    events: &[
        "on_change(FnMut(ValueChange<String>))",
        "on_focus(FnMut(bool))",
        "on_blur(FnMut())",
        "on_key(FnMut(Key) -> bool)",
        "on_invalid_input(FnMut())",
    ],
    dsl: r#"
let name = Signal::new(String::new());
ui.minecraft_text_field("world_name")
    .placeholder("World name")
    .bind_text(name);
"#,
};

fn text_field(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_text_field("default")
        .placeholder(preview.text("text_field"))
        .bind_text(Signal::new(String::new()))
        .disabled(preview.disabled());
    ui.minecraft_text("mixed_label")
        .text(preview.text("text_mixed_width"))
        .wrap(true);
    ui.minecraft_text_field("mixed_width")
        .accessibility_label(preview.text("text_mixed_width"))
        .bind_text(Signal::new(preview.text("text_mixed_sample").get()))
        .disabled(preview.disabled());
    ui.minecraft_text_field("numeric")
        .placeholder(preview.text("state_numbers"))
        .filter(MinecraftTextFilter::Number)
        .disabled(preview.disabled());
    ui.minecraft_text_field("password")
        .placeholder(preview.text("state_password"))
        .password(true)
        .disabled(preview.disabled());
    ui.minecraft_text_field("readonly")
        .placeholder(preview.text("state_readonly"))
        .bind_text(Signal::new("Alex".into()))
        .readonly(true)
        .disabled(preview.disabled());
    ui.minecraft_text_field("disabled")
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    let name = Signal::new(String::new());
    let error_name = name.clone();
    let label = preview.text("name_too_short");
    let current = preview.clone();
    ui.minecraft_form_field("validation")
        .label(preview.text("validation_example"))
        .hint(preview.text("name_hint"))
        .required(true)
        .error(Binding::derive(move || {
            let text = error_name.get();
            if !text.is_empty() && text.trim().chars().count() < 3 {
                label.get()
            } else {
                String::new()
            }
        }))
        .content(move |ui| {
            ui.minecraft_text_field("name")
                .placeholder(current.text("text_field"))
                .bind_text(name.clone())
                .disabled(current.disabled());
        });
    let current = preview.clone();
    ui.minecraft_form_field("server_error")
        .label(preview.text("server_error"))
        .error(preview.text("name_taken"))
        .content(move |ui| {
            ui.minecraft_text_field("name")
                .bind_text(Signal::new("Steve".into()))
                .disabled(current.disabled());
        });
}
