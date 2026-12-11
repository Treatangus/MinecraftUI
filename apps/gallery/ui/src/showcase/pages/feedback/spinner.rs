//! 加载指示器的尺寸、颜色和动画示例。

use minecraftui::{MinecraftSpinnerColor, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::animation_toggle::animation_toggle;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSpinner",
    group: Group::Feedback,
    icon: "rotate",
    supports_disabling: false,
    render: spinner,
    properties: &["diameter", "color", "animated"],
    events: &[],
    dsl: r#"
ui.minecraft_spinner("loading")
    .diameter(48.0)
    .color(MinecraftSpinnerColor::Black)
    .animated(true);
"#,
};

fn spinner(ui: &mut Ui, preview: &Preview) {
    let animated = animation_toggle(ui, preview);
    let width = preview.example_width();
    ui.minecraft_text("sizes_title")
        .text(preview.text("spinner_sizes"))
        .font_size(17.0);
    let sizes = |ui: &mut Ui| {
        for (id, diameter) in [("default", 48.0), ("medium", 64.0), ("large", 80.0)] {
            ui.column(id).gap(2.0).content(|ui| {
                ui.minecraft_spinner("indicator")
                    .diameter(diameter)
                    .animated(animated.clone());
                ui.minecraft_text("diameter")
                    .text(format!("{diameter} px"))
                    .font_size(13.0);
            });
        }
    };
    if width >= 286.0 {
        ui.row("sizes").gap(10.0).content(sizes);
    } else {
        ui.column("sizes").gap(10.0).content(sizes);
    }

    ui.minecraft_text("colors_title")
        .text(preview.text("spinner_colors"))
        .font_size(17.0);
    let colors = |ui: &mut Ui| {
        for (label, color, background) in [
            ("spinner_white", MinecraftSpinnerColor::White, 0xff1e1e1f),
            ("spinner_black", MinecraftSpinnerColor::Black, 0xffd0d1d4),
        ] {
            let animated = animated.clone();
            ui.column(label).gap(4.0).content(|ui| {
                ui.minecraft_text("label")
                    .text(preview.text(label))
                    .font_size(15.0);
                ui.minecraft_app("background")
                    .background(background)
                    .content(move |ui| {
                        ui.column("swatch").padding(12.0).content(|ui| {
                            ui.minecraft_spinner("indicator")
                                .diameter(48.0)
                                .color(color)
                                .animated(animated.clone());
                        });
                    });
            });
        }
    };
    if width >= 230.0 {
        ui.row("colors").gap(10.0).content(colors);
    } else {
        ui.column("colors").gap(10.0).content(colors);
    }
}
