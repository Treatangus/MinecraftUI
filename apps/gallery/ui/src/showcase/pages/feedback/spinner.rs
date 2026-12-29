/*! 加载指示器的尺寸、颜色和动画示例。 */

use minecraftui::{MinecraftSpinnerColor, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::animation_toggle::animation_toggle;

/** 旋转指示器页的尺寸和颜色配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSpinner",
    group: Group::Feedback,
    icon: "rotate",
    supports_disabling: false,
    render: spinner,
    properties: &["speed", "diameter", "color", "animated"],
    events: &[],
    example: sample!(feedback::spinner),
};

/** 比较不同尺寸和颜色的加载动画。 */
fn spinner(ui: &mut Ui, preview: &Preview) {
    let animated = animation_toggle(ui, preview);
    let width = preview.example_width();
    ui.text(preview.text("spinner_sizes")).font_size(17.0);
    let sizes = |ui: &mut Ui| {
        for (id, diameter) in [("default", 48.0), ("medium", 64.0), ("large", 80.0)] {
            ui.key(format!("column:{}", id), |ui| {
                ui.column().gap(2.0).content(|ui| {
                    ui.spinner()
                        .diameter(diameter)
                        .speed(diameter / 48.0)
                        .animated(animated.clone());
                    ui.text(format!("{diameter} px")).font_size(13.0);
                });
            });
        }
    };
    if width >= 286.0 {
        ui.row().gap(10.0).content(sizes);
    } else {
        ui.column().gap(10.0).content(sizes);
    }

    ui.text(preview.text("spinner_colors")).font_size(17.0);
    let colors = |ui: &mut Ui| {
        for (label, color, background) in [
            ("spinner_white", MinecraftSpinnerColor::White, 0xff1e1e1f),
            ("spinner_black", MinecraftSpinnerColor::Black, 0xffd0d1d4),
        ] {
            let animated = animated.clone();
            ui.key(format!("column:{}", label), |ui| {
                ui.column().gap(4.0).content(|ui| {
                    ui.text(preview.text(label)).font_size(15.0);
                    ui.app().background(background).content(move |ui| {
                        ui.column().padding(12.0).content(|ui| {
                            ui.spinner()
                                .diameter(48.0)
                                .color(color)
                                .animated(animated.clone());
                        });
                    });
                });
            });
        }
    };
    if width >= 230.0 {
        ui.row().gap(10.0).content(colors);
    } else {
        ui.column().gap(10.0).content(colors);
    }
}
