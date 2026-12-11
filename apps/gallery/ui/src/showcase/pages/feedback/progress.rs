//! 进度条样式、颜色和加载状态示例。

use minecraftui::{Binding, MinecraftProgressStyle, MinecraftProgressVariant, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::animation_toggle::animation_toggle;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftProgress",
    group: Group::Feedback,
    icon: "rotate-content",
    supports_disabling: false,
    render: progress,
    properties: &[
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
    dsl: r#"
ui.minecraft_progress("loading")
    .label("Loading world")
    .value(64.0)
    .max(100.0)
    .show_value(true);

ui.minecraft_progress("download")
    .style(MinecraftProgressStyle::Minimal)
    .color(0xff2e6be5)
    .indeterminate(true)
    .show_value(false);
"#,
};

fn progress(ui: &mut Ui, preview: &Preview) {
    let value = Signal::new(64_u8);
    ui.minecraft_slider("progress_control")
        .bind_value(value.clone());
    let fraction = Binding::derive(move || f32::from(value.get()));
    let animated = animation_toggle(ui, preview);
    for (group, style) in [
        ("progress_matrix", MinecraftProgressStyle::Matrix),
        ("progress_minimal", MinecraftProgressStyle::Minimal),
    ] {
        ui.column(group).gap(8.0).content(|ui| {
            ui.minecraft_text("title")
                .text(preview.text(group))
                .font_size(17.0);
            ui.minecraft_progress("normal")
                .style(style)
                .value(fraction.clone())
                .show_value(style == MinecraftProgressStyle::Matrix);
            ui.minecraft_progress("success")
                .style(style)
                .label(preview.text("state_success"))
                .variant(MinecraftProgressVariant::Success)
                .value(100.0);
            ui.minecraft_progress("error")
                .style(style)
                .label(preview.text("state_error"))
                .variant(MinecraftProgressVariant::Error)
                .value(35.0);
            ui.minecraft_progress("search")
                .style(style)
                .label(preview.text("progress_indeterminate"))
                .show_value(false)
                .indeterminate(animated.clone());
            for (id, color) in [
                ("progress_blue", 0xff2e6be5),
                ("progress_red", 0xff9a3f3f),
                ("progress_orange", 0xffff8800),
            ] {
                ui.minecraft_progress(id)
                    .style(style)
                    .label(preview.text(id))
                    .value(64.0)
                    .color(color);
            }
        });
    }
}
