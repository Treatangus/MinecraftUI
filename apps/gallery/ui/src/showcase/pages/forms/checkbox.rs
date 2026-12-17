//! 复选框的选中、混合与禁用状态。

use minecraftui::{Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCheckbox",
    group: Group::Forms,
    icon: "check-white",
    supports_disabling: true,
    render: checkbox,
    properties: &[
        "text",
        "bind_checked",
        "indeterminate",
        "readonly",
        "disabled",
        "font_size",
        "color",
    ],
    events: &["on_change(FnMut(ValueChange<bool>))"],
    dsl: r#"
let coordinates = Signal::new(false);
ui.minecraft_checkbox("coordinates")
    .text("Show coordinates")
    .bind_checked(coordinates);
"#,
};

fn checkbox(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_checkbox("coordinates")
        .text(preview.text("checkbox"))
        .bind_checked(Signal::new(true))
        .disabled(preview.disabled());
    ui.minecraft_checkbox("unchecked")
        .text(preview.text("state_unchecked"))
        .bind_checked(Signal::new(false))
        .disabled(preview.disabled());
    ui.minecraft_checkbox("mixed")
        .text(preview.text("state_mixed"))
        .indeterminate(true)
        .disabled(preview.disabled());
    ui.minecraft_checkbox("readonly")
        .text(preview.text("state_readonly"))
        .readonly(true)
        .bind_checked(Signal::new(true))
        .disabled(preview.disabled());
    ui.minecraft_checkbox("disabled")
        .text(preview.text("state_disabled"))
        .disabled(true);
    let current = preview.clone();
    ui.minecraft_form_field("validation")
        .required(true)
        .error(preview.text("settings_required"))
        .content(move |ui| {
            ui.minecraft_checkbox("required_checked")
                .text(current.text("validation_example"))
                .disabled(current.disabled());
        });
}
