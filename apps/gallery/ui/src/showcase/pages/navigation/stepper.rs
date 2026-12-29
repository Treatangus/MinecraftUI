/*! 线性和自由导航的步骤条。 */

use minecraftui::{MinecraftStepperItem, Ui};

use super::list::{BIOMES, list_heading};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 步骤条页的导航方式与步骤配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftStepper",
    group: Group::Navigation,
    icon: "enter",
    supports_disabling: true,
    render: stepper,
    properties: &[
        "items",
        "linear",
        "bind_step",
        "optional_label",
        "previous_label",
        "next_label",
        "content",
        "disabled",
        "available_width",
    ],
    events: &["on_change(FnMut(ValueChange<Option<MinecraftStepperValue>>))"],
    example: sample!(navigation::stepper),
};

/** 展示线性导航与自由切换步骤。 */
fn stepper(ui: &mut Ui, preview: &Preview) {
    let width = (preview.example_width() - 30.0).max(0.0);
    let items = || {
        BIOMES[..3]
            .iter()
            .enumerate()
            .map(|(index, &key)| {
                MinecraftStepperItem::new(key, preview.text(key)).optional(index == 1)
            })
            .collect()
    };
    for (id, linear) in [("linear", true), ("free", false)] {
        let label = if linear {
            "stepper_linear"
        } else {
            "stepper_free"
        };
        list_heading(ui, preview, label);
        ui.key(format!("stepper:{}", id), |ui| {
            ui.stepper()
                .items(items())
                .linear(linear)
                .available_width(width)
                .optional_label(preview.text("state_optional"))
                .previous_label(preview.text("previous"))
                .next_label(preview.text("next"))
                .content(|item, _, ui| {
                    ui.text(item.label());
                })
                .disabled(preview.disabled());
        });
    }
}
