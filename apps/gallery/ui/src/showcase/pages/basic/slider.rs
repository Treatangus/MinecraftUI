//! 连续与分段滑块。

use minecraftui::{Signal, Ui};

use crate::locales::level;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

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
        "readonly",
        "disabled",
        "frame",
    ],
    events: &["on_commit(FnMut(ValueChange<u8>))"],
    dsl: r#"
let distance = Signal::new(50_u8);
ui.minecraft_slider("distance")
    .range(0..=100)
    .segments(4)
    .bind_value(distance);
ui.minecraft_slider("music")
    .size((56.0, 180.0))
    .vertical(true)
    .color(0xff2e6be5);
"#,
};

fn slider(ui: &mut Ui, preview: &Preview) {
    for (key, value, segments) in [
        ("continuous_level", &preview.volume, 0),
        ("segmented_level", &preview.intensity, 4),
    ] {
        ui.minecraft_text(format!("{key}_caption"))
            .text(level(&preview.locale, key, value));
        ui.minecraft_slider(key)
            .height(58.0)
            .segments(segments)
            .bind_value(value.clone())
            .disabled(preview.disabled());
    }
    ui.minecraft_text("disabled_caption")
        .text(preview.text("state_disabled"));
    ui.minecraft_slider("disabled")
        .segments(4)
        .bind_value(Signal::new(50))
        .disabled(true);
    ui.minecraft_text("vertical_title")
        .text(preview.text("slider_vertical"))
        .font_size(17.0);
    let vertical = Signal::new(55);
    ui.row("vertical_tracks").gap(8.0).content(|ui| {
        ui.minecraft_slider("music")
            .size((56.0, 180.0))
            .vertical(true)
            .bind_value(vertical.clone())
            .disabled(preview.disabled());
        ui.minecraft_slider("custom")
            .size((56.0, 180.0))
            .vertical(true)
            .readonly(true)
            .color(0xff2e6be5)
            .bind_value(Signal::new(35))
            .disabled(preview.disabled());
    });
    ui.minecraft_text("vertical_value")
        .text(level(&preview.locale, "continuous_level", &vertical));
    let current = preview.clone();
    ui.minecraft_form_field("validation")
        .label(preview.text("validation_example"))
        .error(preview.text("slider_too_low"))
        .content(move |ui| {
            ui.minecraft_slider("low_value")
                .bind_value(Signal::new(20))
                .disabled(current.disabled());
        });
}
