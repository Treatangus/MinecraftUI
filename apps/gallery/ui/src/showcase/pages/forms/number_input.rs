//! 数值范围、步长与字段校验。

use minecraftui::{Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftNumberInput",
    group: Group::Forms,
    icon: "plus",
    supports_disabling: true,
    render: number_input,
    properties: &[
        "bind_value",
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
    ],
    events: &["on_change(FnMut(ValueChange<Option<f64>>))"],
    dsl: r#"
ui.minecraft_number_input("count")
    .label("Item count")
    .min(0.0)
    .max(64.0)
    .step(4.0)
    .bind_value(Signal::new(Some(24.0)));
"#,
};

fn number_input(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_number_input("count")
        .label(preview.text("item_count"))
        .min(0.0)
        .max(64.0)
        .step(4.0)
        .bind_value(Signal::new(Some(24.0)))
        .disabled(preview.disabled());
    ui.minecraft_number_input("readonly")
        .label(preview.text("state_readonly"))
        .bind_value(Signal::new(Some(12.0)))
        .readonly(true)
        .disabled(preview.disabled());
    ui.minecraft_number_input("disabled")
        .label(preview.text("state_disabled"))
        .disabled(true);
    let current = preview.clone();
    ui.minecraft_form_field("invalid")
        .label(preview.text("validation_example"))
        .error(preview.text("number_required"))
        .required(true)
        .content(move |ui| {
            ui.minecraft_number_input("count")
                .bind_value(Signal::new(Some(0.0)))
                .disabled(current.disabled());
        });
}
