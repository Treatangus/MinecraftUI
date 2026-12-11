//! 提示浮层的位置、延迟和内容示例。

use minecraftui::{MinecraftButtonStyle, MinecraftTooltipPlacement, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTooltip",
    group: Group::Overlays,
    icon: "question-mark",
    supports_disabling: true,
    render: tooltip,
    properties: &[
        "trigger_content",
        "popup_content",
        "placement",
        "delay",
        "elevation",
        "disabled",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_tooltip("seed_help", "Copy the world seed")
    .placement(MinecraftTooltipPlacement::Top)
    .delay(250)
    .trigger_content(|ui| { ui.minecraft_button("copy").text("Copy"); });
"#,
};

fn tooltip(ui: &mut Ui, preview: &Preview) {
    for (key, placement, delay) in [
        ("tooltip_top", MinecraftTooltipPlacement::Top, 150),
        ("tooltip_bottom", MinecraftTooltipPlacement::Bottom, 0),
        ("tooltip_start", MinecraftTooltipPlacement::Start, 0),
        ("tooltip_end", MinecraftTooltipPlacement::End, 0),
    ] {
        let content = preview.clone();
        ui.minecraft_tooltip(key, preview.text("tooltip_hint"))
            .width(174.0)
            .placement(placement)
            .delay(delay)
            .disabled(preview.disabled())
            .trigger_content(move |ui| {
                ui.minecraft_button("target")
                    .text(content.text(key))
                    .disabled(content.disabled());
            });
    }
    let (trigger, content) = (preview.clone(), preview.clone());
    ui.minecraft_tooltip("custom", "")
        .width(174.0)
        .disabled(preview.disabled())
        .trigger_content(move |ui| {
            ui.minecraft_button("target")
                .text(trigger.text("tooltip_custom"))
                .style(MinecraftButtonStyle::Green)
                .disabled(trigger.disabled());
        })
        .popup_content(180.0, move |ui| {
            ui.minecraft_text("title")
                .text(content.text("tooltip_target"))
                .font_size(17.0)
                .color(0xff8cce79);
            ui.minecraft_text("message")
                .text(content.text("modal_title"))
                .font_size(13.0);
        });
}
