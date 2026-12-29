/*! 徽标、圆点提示和自定义颜色示例。 */

use minecraftui::Ui;

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 徽标页的内容与外观属性。 */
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
    example: sample!(data::badge),
};

/** 演示圆点提示和自定义徽标颜色。 */
fn badge(ui: &mut Ui, preview: &Preview) {
    let size = crate::dimensions::SIZE_MEDIUM;
    let gap = 8.0;
    if preview.example_width() >= size.0 * 2.0 + gap {
        ui.row()
            .gap(gap)
            .content(|ui| button_badges(ui, preview, size));
    } else {
        ui.column()
            .gap(gap)
            .content(|ui| button_badges(ui, preview, size));
    }
    ui.row().gap(8.0).content(|ui| {
        ui.badge()
            .text("VIP")
            .color(0xff764fc5)
            .inline(true)
            .disabled(preview.disabled());
        ui.badge()
            .anchor(preview.text("appbar_social"))
            .text("12")
            .color(0xffb74766)
            .disabled(preview.disabled());
    });
}

/** 在操作按钮上叠加徽标。 */
fn button_badges(ui: &mut Ui, preview: &Preview, size: (f32, f32)) {
    for (id, label, dot) in [
        ("count", "badge_messages", false),
        ("dot", "badge_notifications", true),
    ] {
        let content = preview.clone();
        ui.key(format!("badge:{}", id), |ui| {
            ui.badge()
                .width(size.0)
                .text("3")
                .dot(dot)
                .anchor_content(move |ui| {
                    ui.button(content.text(label))
                        .size(size)
                        .font_size(crate::dimensions::FONT_LABEL)
                        .disabled(content.disabled());
                })
                .disabled(preview.disabled());
        });
    }
}
