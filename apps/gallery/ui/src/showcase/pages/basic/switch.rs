/*! 开关的可用、只读与禁用状态。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 开关页的绑定与交互属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSwitch",
    group: Group::Basic,
    icon: "activate",
    supports_disabling: true,
    render: switch,
    properties: &[
        "indicator",
        "text",
        "bind_checked",
        "readonly",
        "disabled",
        "font_size",
        "frame",
        "checked_icon",
        "unchecked_icon",
        "label_gap",
        "label_position",
        "label_content",
        "default_checked",
        "checked",
        "color",
    ],
    events: &["on_change(FnMut(ValueChange<bool>))"],
    example: sample!(basic::switch),
};

/** 对比可用、只读和禁用的开关。 */
fn switch(ui: &mut Ui, preview: &Preview) {
    ui.switch()
        .checked_icon("mc-check-white")
        .unchecked_icon("mc-cross-white")
        .text(preview.text("audio"))
        .bind_checked(&preview.enabled)
        .disabled(preview.disabled());
    ui.switch()
        .text(preview.text("state_readonly"))
        .default_checked(true)
        .readonly(true)
        .disabled(preview.disabled());
    ui.switch()
        .text(preview.text("state_disabled_off"))
        .disabled(true)
        .default_checked(false);
    ui.switch()
        .text(preview.text("state_disabled_on"))
        .disabled(true)
        .default_checked(true);
    let current = preview.clone();
    ui.form_field()
        .required(true)
        .error(preview.text("settings_required"))
        .content(move |ui| {
            ui.switch()
                .text(current.text("validation_example"))
                .disabled(current.disabled());
        });
}
