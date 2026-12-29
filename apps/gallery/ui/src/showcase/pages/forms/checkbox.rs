/*! 复选框的选中、混合与禁用状态。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 复选框页的状态和交互属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCheckbox",
    group: Group::Forms,
    icon: "check-white",
    supports_disabling: true,
    render: checkbox,
    properties: &[
        "text",
        "bind_checked",
        "label_position",
        "label_gap",
        "label_content",
        "indicator_size",
        "frame",
        "indeterminate",
        "readonly",
        "disabled",
        "font_size",
        "color",
        "default_checked",
        "checked",
    ],
    events: &["on_change(FnMut(ValueChange<bool>))"],
    example: sample!(forms::checkbox),
};

/** 对比选中、混合与禁用的复选框。 */
fn checkbox(ui: &mut Ui, preview: &Preview) {
    ui.checkbox()
        .text(preview.text("checkbox"))
        .default_checked(true)
        .disabled(preview.disabled());
    ui.checkbox()
        .text(preview.text("state_unchecked"))
        .default_checked(false)
        .disabled(preview.disabled());
    ui.checkbox()
        .text(preview.text("state_mixed"))
        .indeterminate(true)
        .disabled(preview.disabled());
    ui.checkbox()
        .text(preview.text("state_readonly"))
        .readonly(true)
        .default_checked(true)
        .disabled(preview.disabled());
    ui.checkbox()
        .text(preview.text("state_disabled"))
        .disabled(true);
    let current = preview.clone();
    ui.form_field()
        .required(true)
        .error(preview.text("settings_required"))
        .content(move |ui| {
            ui.checkbox()
                .text(current.text("validation_example"))
                .disabled(current.disabled());
        });
}
