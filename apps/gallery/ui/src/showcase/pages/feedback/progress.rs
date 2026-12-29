/*! 进度条样式、颜色和加载状态示例。 */

use minecraftui::{Binding, MinecraftProgressStyle, MinecraftProgressVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::animation_toggle::animation_toggle;

/** 进度条页的范围与样式属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftProgress",
    group: Group::Feedback,
    icon: "rotate-content",
    supports_disabling: false,
    render: progress,
    properties: &[
        "range",
        "track_height",
        "value_format",
        "animated",
        "value",
        "max",
        "label",
        "show_value",
        "indeterminate",
        "style",
        "variant",
        "color",
    ],
    events: &[],
    example: sample!(feedback::progress),
};

/** 展示不同颜色、进度和加载状态的进度条。 */
fn progress(ui: &mut Ui, preview: &Preview) {
    let value = ui.state(64.0_f64);
    ui.slider().bind_value(&value);
    let fraction = Binding::derive(move || value.get() as f32);
    let animated = animation_toggle(ui, preview);
    ui.progress()
        .range(0.0..=100.0)
        .track_height(14.)
        .label(preview.text("progress_formatted"))
        .value_format(|v| format!("{v:.0} / 100"))
        .value(fraction.clone());
    for (group, style) in [
        ("progress_matrix", MinecraftProgressStyle::Matrix),
        ("progress_minimal", MinecraftProgressStyle::Minimal),
    ] {
        ui.key(format!("column:{}", group), |ui| {
            ui.column().gap(8.0).content(|ui| {
                ui.text(preview.text(group)).font_size(17.0);
                ui.progress()
                    .style(style)
                    .value(fraction.clone())
                    .show_value(style == MinecraftProgressStyle::Matrix);
                ui.progress()
                    .style(style)
                    .label(preview.text("state_success"))
                    .variant(MinecraftProgressVariant::Success)
                    .value(100.0);
                ui.progress()
                    .style(style)
                    .label(preview.text("state_error"))
                    .variant(MinecraftProgressVariant::Error)
                    .value(35.0);
                ui.progress()
                    .style(style)
                    .label(preview.text("progress_indeterminate"))
                    .show_value(false)
                    .indeterminate(animated.clone());
                for (id, color) in [
                    ("progress_blue", 0xff2e6be5),
                    ("progress_red", 0xff9a3f3f),
                    ("progress_orange", 0xffff8800),
                ] {
                    ui.key(format!("progress:{}", id), |ui| {
                        ui.progress()
                            .style(style)
                            .label(preview.text(id))
                            .value(64.0)
                            .color(color);
                    });
                }
            });
        });
    }
}
