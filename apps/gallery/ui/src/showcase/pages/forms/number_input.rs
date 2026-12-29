/*! 数值范围、步长与字段校验。 */

use minecraftui::{MinecraftNumberInputLayout, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 数字输入页的范围与步长属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftNumberInput",
    group: Group::Forms,
    icon: "plus",
    supports_disabling: true,
    render: number_input,
    properties: &[
        "bind_value",
        "layout",
        "suffix",
        "editable",
        "repeat",
        "min",
        "max",
        "step",
        "label",
        "readonly",
        "disabled",
        "description",
        "hint",
        "placeholder",
        "required",
        "default_value",
        "value",
    ],
    events: &[
        "on_change(FnMut(ValueChange<f64>))",
        "on_commit(FnMut(ValueChange<f64>))",
        "on_optional_change(FnMut(ValueChange<Option<f64>>))",
    ],
    example: sample!(forms::number_input),
};

/** 演示数字取值限制、步长和字段校验。 */
fn number_input(ui: &mut Ui, preview: &Preview) {
    ui.number_input()
        .label(preview.text("item_count"))
        .min(0.0)
        .max(64.0)
        .step(4.0)
        .layout(MinecraftNumberInputLayout::Horizontal)
        .repeat(true)
        .default_value(24.0)
        .disabled(preview.disabled());
    ui.number_input()
        .label(preview.text("state_readonly"))
        .layout(MinecraftNumberInputLayout::Basic)
        .default_value(12.0)
        .readonly(true)
        .disabled(preview.disabled());
    ui.number_input()
        .label(preview.text("state_disabled"))
        .disabled(true);
    let current = preview.clone();
    ui.form_field()
        .label(preview.text("validation_example"))
        .error(preview.text("number_required"))
        .required(true)
        .content(move |ui| {
            ui.number_input()
                .default_value(0.0)
                .disabled(current.disabled());
        });
}
