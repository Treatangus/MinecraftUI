/*! 单选项和单选组。 */

use minecraftui::{MinecraftRadioGroupDirection, MinecraftRadioOption, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 独立单选项页的属性与事件。 */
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
        "label_position",
        "label_gap",
        "label_content",
        "indicator_size",
        "frame",
        "readonly",
        "disabled",
        "font_size",
        "default_selection",
        "selection",
    ],
    events: &["on_change(FnMut(ValueChange<usize>))"],
    example: sample!(forms::radio),
};

/** 展示单选项的外观和选中状态。 */
fn radio(ui: &mut Ui, preview: &Preview) {
    if preview.example_width() >= 480.0 {
        ui.row().gap(16.0).content(|ui| {
            radio_shape(ui, preview, "radio_square", false);
            radio_shape(ui, preview, "radio_diamond", true);
        });
    } else {
        radio_shape(ui, preview, "radio_square", false);
        radio_shape(ui, preview, "radio_diamond", true);
    }
    ui.text(preview.text("button_custom_colors"))
        .font_size(17.0);
    let selection = ui.state(0_usize);
    ui.column().gap(6.0).content(|ui| {
        for (index, (label, color)) in [
            ("button_color_orange", 0xffd85e30),
            ("button_color_purple", 0xff824bb0),
        ]
        .into_iter()
        .enumerate()
        {
            ui.key(format!("radio:{}", label), |ui| {
                ui.radio()
                    .text(preview.text(label))
                    .color(color)
                    .option(index)
                    .bind_selection(&selection)
                    .disabled(preview.disabled());
            });
        }
    });
    let current = preview.clone();
    ui.form_field()
        .required(true)
        .error(preview.text("selection_required"))
        .content(move |ui| {
            ui.radio()
                .text(current.text("validation_example"))
                .disabled(current.disabled());
        });
}

/** 单选组页的选项与值绑定。 */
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
        "default_selection",
        "selection",
    ],
    events: &["on_change(FnMut(ValueChange<usize>))"],
    example: sample!(forms::radio_group),
};

/** 演示一组选项之间的互斥选择。 */
fn radio_group(ui: &mut Ui, preview: &Preview) {
    let options = || {
        vec![
            MinecraftRadioOption::new(0, preview.text("radio_first")),
            MinecraftRadioOption::new(1, preview.text("radio_second")),
            MinecraftRadioOption::new(2, preview.text("state_disabled")).disabled(true),
        ]
    };
    ui.radio_group()
        .label(preview.text("state_default"))
        .options(options())
        .direction(MinecraftRadioGroupDirection::Vertical)
        .default_selection(1)
        .disabled(preview.disabled());
    ui.radio_group()
        .label(preview.text("state_readonly"))
        .options(options())
        .direction(MinecraftRadioGroupDirection::Horizontal)
        .default_selection(0)
        .readonly(true)
        .disabled(preview.disabled());
}

/** 展示单选指示器的形状选择。 */
fn radio_shape(ui: &mut Ui, preview: &Preview, shape: &'static str, rotate: bool) {
    /* 两种形状分别绑定选择值，便于对照同一状态下的绘制。 */
    let selection = ui.state(0);
    ui.key(format!("column:{}", shape), |ui| {
        ui.column().gap(6.0).content(|ui| {
            ui.text(preview.text(shape)).font_size(17.0);
            for (option, key) in ["radio_first", "radio_second"].into_iter().enumerate() {
                ui.key(format!("radio:{}", key), |ui| {
                    ui.radio()
                        .text(preview.text(key))
                        .rotate(rotate)
                        .option(option)
                        .bind_selection(&selection)
                        .disabled(preview.disabled());
                });
            }
            ui.radio()
                .text(preview.text("state_readonly"))
                .rotate(rotate)
                .readonly(true)
                .default_selection(0)
                .disabled(preview.disabled());
            ui.radio()
                .text(preview.text("state_disabled"))
                .rotate(rotate)
                .disabled(true);
        });
    });
}
