//! 单选项和单选组。

use minecraftui::{MinecraftRadioGroupDirection, MinecraftRadioOption, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftRadio",
    group: Group::Forms,
    icon: "marquee",
    supports_disabling: true,
    render: radio,
    properties: &[
        "text",
        "option",
        "rotate",
        "color",
        "bind_selection",
        "readonly",
        "disabled",
        "font_size",
    ],
    events: &["on_change(FnMut(ValueChange<usize>))"],
    dsl: r#"
let mode = Signal::new(0_usize);
ui.minecraft_radio("creative")
    .text("Creative")
    .rotate(true)
    .option(1)
    .bind_selection(mode);
"#,
};

fn radio(ui: &mut Ui, preview: &Preview) {
    if preview.example_width() >= 480.0 {
        ui.row("shapes").gap(16.0).content(|ui| {
            radio_shape(ui, preview, "radio_square", false);
            radio_shape(ui, preview, "radio_diamond", true);
        });
    } else {
        radio_shape(ui, preview, "radio_square", false);
        radio_shape(ui, preview, "radio_diamond", true);
    }
    ui.minecraft_text("radio_colors")
        .text(preview.text("button_custom_colors"))
        .font_size(17.0);
    let selection = Signal::new(0_usize);
    ui.column("colored_radios").gap(6.0).content(|ui| {
        for (index, (label, color)) in [
            ("button_color_orange", 0xffd85e30),
            ("button_color_purple", 0xff824bb0),
        ]
        .into_iter()
        .enumerate()
        {
            ui.minecraft_radio(label)
                .text(preview.text(label))
                .color(color)
                .option(index)
                .bind_selection(selection.clone())
                .disabled(preview.disabled());
        }
    });
    let current = preview.clone();
    ui.minecraft_form_field("validation")
        .required(true)
        .error(preview.text("selection_required"))
        .content(move |ui| {
            ui.minecraft_radio("required_choice")
                .text(current.text("validation_example"))
                .disabled(current.disabled());
        });
}

pub(in crate::showcase) const RADIO_GROUP_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftRadioGroup",
    group: Group::Forms,
    icon: "marquee-new",
    supports_disabling: true,
    render: radio_group,
    properties: &[
        "options",
        "label",
        "direction",
        "bind_selection",
        "readonly",
        "disabled",
        "font_size",
        "gap",
    ],
    events: &["on_change(FnMut(ValueChange<usize>))"],
    dsl: r#"
ui.minecraft_radio_group("modes")
    .options(vec![
        MinecraftRadioOption::new(0, "Survival"),
        MinecraftRadioOption::new(1, "Creative"),
    ])
    .bind_selection(Signal::new(0_usize));
"#,
};

fn radio_group(ui: &mut Ui, preview: &Preview) {
    let options = || {
        vec![
            MinecraftRadioOption::new(0, preview.text("radio_first")),
            MinecraftRadioOption::new(1, preview.text("radio_second")),
            MinecraftRadioOption::new(2, preview.text("state_disabled")).disabled(true),
        ]
    };
    ui.minecraft_radio_group("vertical")
        .label(preview.text("state_default"))
        .options(options())
        .direction(MinecraftRadioGroupDirection::Vertical)
        .bind_selection(Signal::new(1))
        .disabled(preview.disabled());
    ui.minecraft_radio_group("inline")
        .label(preview.text("state_readonly"))
        .options(options())
        .direction(MinecraftRadioGroupDirection::Horizontal)
        .bind_selection(Signal::new(0))
        .readonly(true)
        .disabled(preview.disabled());
}

fn radio_shape(ui: &mut Ui, preview: &Preview, shape: &'static str, rotate: bool) {
    // 两种形状分别绑定选择值，便于对照同一状态下的绘制。
    let selection = Signal::new(0);
    ui.column(shape).gap(6.0).content(|ui| {
        ui.minecraft_text("shape")
            .text(preview.text(shape))
            .font_size(17.0);
        for (option, key) in ["radio_first", "radio_second"].into_iter().enumerate() {
            ui.minecraft_radio(key)
                .text(preview.text(key))
                .rotate(rotate)
                .option(option)
                .bind_selection(selection.clone())
                .disabled(preview.disabled());
        }
        ui.minecraft_radio("readonly")
            .text(preview.text("state_readonly"))
            .rotate(rotate)
            .readonly(true)
            .bind_selection(Signal::new(0))
            .disabled(preview.disabled());
        ui.minecraft_radio("disabled")
            .text(preview.text("state_disabled"))
            .rotate(rotate)
            .disabled(true);
    });
}
