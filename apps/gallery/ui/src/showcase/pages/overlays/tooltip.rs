/*! 提示浮层的位置、延迟和内容示例。 */

use minecraftui::{MinecraftButtonVariant, MinecraftTooltipPlacement, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 工具提示页的位置、延迟和内容属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftTooltip",
    group: Group::Overlays,
    icon: "question-mark",
    supports_disabling: true,
    render: tooltip,
    properties: &[
        "show_on_hover",
        "show_on_focus",
        "long_press_delay",
        "trigger_content",
        "popup_content",
        "placement",
        "delay",
        "elevation",
        "disabled",
    ],
    events: &[],
    example: sample!(overlays::tooltip),
};

/** 比较工具提示在不同位置和延迟下的显示效果。 */
fn tooltip(ui: &mut Ui, preview: &Preview) {
    for (key, placement, delay) in [
        ("tooltip_top", MinecraftTooltipPlacement::Top, 150),
        ("tooltip_bottom", MinecraftTooltipPlacement::Bottom, 0),
        ("tooltip_start", MinecraftTooltipPlacement::Start, 0),
        ("tooltip_end", MinecraftTooltipPlacement::End, 0),
    ] {
        let content = preview.clone();
        ui.key(format!("tooltip:{}", key), |ui| {
            ui.tooltip(preview.text("tooltip_hint"))
                .width(174.0)
                .placement(placement)
                .delay(delay)
                .disabled(preview.disabled())
                .trigger_content(move |ui| {
                    ui.button(content.text(key)).disabled(content.disabled());
                });
        });
    }
    let (trigger, content) = (preview.clone(), preview.clone());
    ui.tooltip("")
        .width(174.0)
        .disabled(preview.disabled())
        .trigger_content(move |ui| {
            ui.button(trigger.text("tooltip_custom"))
                .variant(MinecraftButtonVariant::Primary)
                .disabled(trigger.disabled());
        })
        .popup_content(180.0, move |ui| {
            ui.text(content.text("tooltip_target"))
                .font_size(17.0)
                .color(0xff8cce79);
            ui.text(content.text("modal_title")).font_size(13.0);
        });
}
