/*! 多行文本输入。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 多行输入页的编辑与布局属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTextArea",
    group: Group::Forms,
    icon: "comments-light",
    supports_disabling: true,
    render: text_area,
    properties: &[
        "placeholder",
        "bind_text",
        "min_rows",
        "max_length",
        "auto_grow",
        "readonly",
        "disabled",
        "font_size",
        "show_counter",
        "variant",
        "title",
        "description",
        "error",
        "default_text",
        "text",
        "max_rows",
    ],
    events: &[
        "on_change(FnMut(ValueChange<String>))",
        "on_submit(FnMut(String))",
        "on_focus(FnMut(bool))",
        "on_blur(FnMut())",
    ],
    example: sample!(forms::text_area),
};

/** 展示多行文本编辑。 */
fn text_area(ui: &mut Ui, preview: &Preview) {
    ui.text_area()
        .min_rows(3)
        .max_rows(6)
        .show_counter(true)
        .max_length(120)
        .auto_grow(true)
        .placeholder(preview.text("notes"))
        .disabled(preview.disabled());
    ui.text_area()
        .min_rows(2)
        .placeholder(preview.text("textarea_fixed"))
        .disabled(preview.disabled());
    ui.text_area()
        .min_rows(2)
        .placeholder(preview.text("state_readonly"))
        .readonly(true)
        .disabled(preview.disabled());
    ui.text_area()
        .min_rows(2)
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    let current = preview.clone();
    ui.form_field()
        .label(preview.text("validation_example"))
        .error(preview.text("description_required"))
        .content(move |ui| {
            ui.text_area()
                .min_rows(2)
                .placeholder(current.text("notes"))
                .disabled(current.disabled());
        });
}
