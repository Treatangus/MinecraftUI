/*! 单行输入与字段校验。 */

use minecraftui::{Binding, MinecraftTextFilter, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 单行输入页的编辑与校验属性。 */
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
        "keyboard_type",
        "password",
        "readonly",
        "disabled",
        "font_size",
        "max_length",
        "clearable",
        "password_toggle",
        "leading_icon",
        "trailing_icon",
        "prefix",
        "suffix",
        "leading_content",
        "trailing_content",
        "show_counter",
        "variant",
        "title",
        "description",
        "error",
        "default_text",
        "text",
    ],
    events: &[
        "on_change(FnMut(ValueChange<String>))",
        "on_focus(FnMut(bool))",
        "on_blur(FnMut())",
        "on_key(FnMut(Key) -> bool)",
        "on_invalid_input(FnMut())",
        "on_clear(FnMut())",
        "on_submit(FnMut(String))",
    ],
    example: sample!(forms::text_field),
};

/** 演示文本输入和字段校验。 */
fn text_field(ui: &mut Ui, preview: &Preview) {
    ui.text_field()
        .placeholder(preview.text("text_field"))
        .max_length(32)
        .show_counter(true)
        .clearable(true)
        .disabled(preview.disabled());
    ui.text(preview.text("text_mixed_width")).wrap(true);
    ui.text_field()
        .accessibility_label(preview.text("text_mixed_width"))
        .default_text(preview.text("text_mixed_sample").get())
        .disabled(preview.disabled());
    ui.text_field()
        .placeholder(preview.text("state_numbers"))
        .filter(MinecraftTextFilter::Number)
        .disabled(preview.disabled());
    ui.text_field()
        .placeholder(preview.text("state_password"))
        .password(true)
        .password_toggle(true)
        .disabled(preview.disabled());
    ui.text_field()
        .variant(minecraftui::MinecraftTextFieldVariant::Outlined)
        .prefix("https://")
        .suffix(":25565")
        .placeholder("example.org")
        .disabled(preview.disabled());
    ui.text_field()
        .placeholder(preview.text("state_readonly"))
        .default_text("Alex")
        .readonly(true)
        .disabled(preview.disabled());
    ui.text_field()
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    let name = ui.state(String::new());
    let error_name = name.clone();
    let label = preview.text("name_too_short");
    let current = preview.clone();
    ui.form_field()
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
            ui.text_field()
                .placeholder(current.text("text_field"))
                .bind_text(&name)
                .disabled(current.disabled());
        });
    let current = preview.clone();
    ui.form_field()
        .label(preview.text("server_error"))
        .error(preview.text("name_taken"))
        .content(move |ui| {
            ui.text_field()
                .default_text("Steve")
                .disabled(current.disabled());
        });
}
