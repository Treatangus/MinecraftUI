//! 徽标、圆点提示和自定义颜色示例。

use minecraftui::{OreUiSize, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftBadge",
    group: Group::Data,
    icon: "heart-outline",
    supports_disabling: true,
    render: badge,
    properties: &[
        "text",
        "anchor",
        "anchor_content",
        "dot",
        "inline",
        "color",
        "elevation",
        "disabled",
        "font_size",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_badge("invites")
    .text("3")
    .anchor("Invites")
    .inline(true);
"#,
};

fn badge(ui: &mut Ui, preview: &Preview) {
    let size = OreUiSize::Medium;
    let gap = 8.0;
    if preview.example_width() >= size.control_width() * 2.0 + gap {
        ui.row("badges")
            .gap(gap)
            .content(|ui| button_badges(ui, preview, size));
    } else {
        ui.column("badges")
            .gap(gap)
            .content(|ui| button_badges(ui, preview, size));
    }
    ui.row("badge_variants").gap(8.0).content(|ui| {
        ui.minecraft_badge("status")
            .text("VIP")
            .color(0xff764fc5)
            .inline(true)
            .disabled(preview.disabled());
        ui.minecraft_badge("attached")
            .anchor(preview.text("appbar_social"))
            .text("12")
            .color(0xffb74766)
            .disabled(preview.disabled());
    });
}

fn button_badges(ui: &mut Ui, preview: &Preview, size: OreUiSize) {
    for (id, label, dot) in [
        ("count", "badge_messages", false),
        ("dot", "badge_notifications", true),
    ] {
        let content = preview.clone();
        ui.minecraft_badge(id)
            .width(size.control_width())
            .text("3")
            .dot(dot)
            .anchor_content(move |ui| {
                ui.minecraft_button("anchor")
                    .size(size)
                    .font_size(size.font_size())
                    .text(content.text(label))
                    .disabled(content.disabled());
            })
            .disabled(preview.disabled());
    }
}
