/*! 连续与分段滑块。 */

use minecraftui::Ui;

use crate::locales::level;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 滑块示例页的属性、事件和可运行示例。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSlider",
    group: Group::Basic,
    icon: "drag",
    supports_disabling: true,
    render: slider,
    properties: &[
        "range",
        "segments",
        "vertical",
        "color",
        "bind_value",
        "bind_field",
        "readonly",
        "disabled",
        "frame",
        "step",
        "tick_interval",
        "show_tick_labels",
        "thumb_size",
        "track_height",
        "show_value",
        "precision",
        "format_value",
        "suffix",
        "default_value",
        "value",
        "min",
        "max",
    ],
    events: &[
        "on_change(FnMut(ValueChange<f64>))",
        "on_commit(FnMut(ValueChange<f64>))",
    ],
    example: sample!(basic::slider),
};

/** 演示分段、独立步长、纵向布局与只读状态。 */
fn slider(ui: &mut Ui, preview: &Preview) {
    for (key, value, segments) in [
        ("continuous_level", &preview.volume, 0),
        ("segmented_level", &preview.intensity, 4),
    ] {
        ui.key(key, |ui| {
            ui.text(level(&preview.locale, key, value));
            ui.slider()
                .height(58.0)
                .segments(segments)
                .bind_value(value)
                .disabled(preview.disabled());
        });
    }
    /* 两个控件只共享数值，滑块每次调节 5%，输入框每次增减 1%。 */
    let level_value = ui.state(83.0);
    ui.slider()
        .range(0.0..=100.0)
        .step(5.0)
        .tick_interval(25.0)
        .show_tick_labels(true)
        .thumb_size((18.0, 28.0))
        .track_height(10.0)
        .suffix("%")
        .bind_value(&level_value)
        .disabled(preview.disabled());
    ui.number_input()
        .min(0.0)
        .max(100.0)
        .step(1.0)
        .suffix("%")
        .bind_value(level_value)
        .disabled(preview.disabled());
    ui.text(preview.text("state_disabled"));
    ui.slider().segments(4).default_value(50.0).disabled(true);
    ui.text(preview.text("slider_vertical")).font_size(17.0);
    let vertical = ui.state(55);
    ui.row().gap(8.0).content(|ui| {
        ui.slider()
            .size((56.0, 180.0))
            .vertical(true)
            .bind_value(&vertical)
            .disabled(preview.disabled());
        ui.slider()
            .size((56.0, 180.0))
            .vertical(true)
            .readonly(true)
            .color(0xff2e6be5)
            .default_value(35.0)
            .disabled(preview.disabled());
    });
    ui.text(level(&preview.locale, "continuous_level", &vertical));
    let current = preview.clone();
    ui.form_field()
        .label(preview.text("validation_example"))
        .error(preview.text("slider_too_low"))
        .content(move |ui| {
            ui.slider().default_value(20.0).disabled(current.disabled());
        });
}
