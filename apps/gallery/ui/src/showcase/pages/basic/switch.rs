//! 开关的可用、只读与禁用状态。

use minecraftui::{Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSwitch",
    group: Group::Basic,
    icon: "activate",
    supports_disabling: true,
    render: switch,
    properties: &[
        "text",
        "bind_checked",
        "readonly",
        "disabled",
        "font_size",
        "frame",
    ],
    events: &["on_change(FnMut(ValueChange<bool>))"],
    dsl: r#"
let sounds = Signal::new(true);
ui.minecraft_switch("sound")
    .text("Sound effects")
    .bind_checked(sounds);
"#,
};

fn switch(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_switch("audio")
        .text(preview.text("audio"))
        .bind_checked(preview.enabled.clone())
        .disabled(preview.disabled());
    ui.minecraft_switch("readonly")
        .text(preview.text("state_readonly"))
        .bind_checked(Signal::new(true))
        .readonly(true)
        .disabled(preview.disabled());
    ui.minecraft_switch("disabled_off")
        .text(preview.text("state_disabled_off"))
        .disabled(true)
        .bind_checked(Signal::new(false));
    ui.minecraft_switch("disabled_on")
        .text(preview.text("state_disabled_on"))
        .disabled(true)
        .bind_checked(Signal::new(true));
    let current = preview.clone();
    ui.minecraft_form_field("validation")
        .required(true)
        .error(preview.text("settings_required"))
        .content(move |ui| {
            ui.minecraft_switch("required_on")
                .text(current.text("validation_example"))
                .disabled(current.disabled());
        });
}
