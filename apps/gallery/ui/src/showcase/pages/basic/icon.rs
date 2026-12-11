//! 命名图标、尺寸及 SVG 像素化示例。

use minecraftui::{MinecraftIconSet, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

const SVG_FLOWER: &str = "M12 2C17 2 18 9 14 10C20 7 24 11 21 15C19 18 15 15 14 14C19 19 15 24 11 22C8 21 9 16 10 14C6 19 0 17 2 12C3 9 7 9 10 10C6 7 8 2 12 2Z";

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftIcon",
    group: Group::Basic,
    icon: "star",
    supports_disabling: false,
    render: icon,
    properties: &["icon_size", "color", "view_box", "pixel_size"],
    events: &[],
    dsl: r#"
ui.minecraft_named_icon("ok", "mc-check-white")
    .icon_size(20.0)
    .color(0xff90e568);
ui.minecraft_svg_icon("triangle", "M12 2L2 22h20L12 2Z")
    .pixel_size(8)
    .icon_size(48.0);
"#,
};

fn icon(ui: &mut Ui, preview: &Preview) {
    let key = MinecraftIconSet::Key
        .names()
        .next()
        .expect("按键图标库至少提供一个图标");
    ui.row("icon_sets").gap(8.0).content(|ui| {
        ui.minecraft_icon("normal", MinecraftIconSet::Normal, "menu")
            .icon_size(24.0);
        ui.minecraft_icon("color", MinecraftIconSet::Color, "work-bench")
            .icon_size(32.0);
        ui.minecraft_icon("key", MinecraftIconSet::Key, key)
            .icon_size(28.0);
        ui.minecraft_icon("tint", MinecraftIconSet::Normal, "home")
            .icon_size(28.0)
            .color(0xff81ca65);
    });
    ui.minecraft_text("icon_sizes")
        .text(preview.text("demo_sizes"))
        .font_size(17.0);
    ui.row("sizes").gap(8.0).content(|ui| {
        for size in [24, 36, 48, 72] {
            ui.column(size.to_string()).gap(4.0).content(|ui| {
                let name = if size == 72 {
                    "mc-key-space"
                } else {
                    "mc-plus"
                };
                ui.minecraft_named_icon("icon", name)
                    .height(72.0)
                    .icon_size(size as f32);
                ui.minecraft_text("size")
                    .text(size.to_string())
                    .font_size(13.0);
            });
        }
    });
    ui.minecraft_text("pixel_title")
        .text(preview.text("icon_pixel_sizes"))
        .font_size(17.0);
    pixel_icons(ui);
}

pub(in crate::showcase) fn pixel_icons(ui: &mut Ui) {
    ui.row("pixels").gap(8.0).content(|ui| {
        for (pixels, color) in [
            (8, 0xff7bd6f2),
            (16, 0xffffae66),
            (24, 0xff8bdb7c),
            (32, 0xffff8da9),
        ] {
            ui.column(pixels.to_string()).gap(6.0).content(|ui| {
                ui.minecraft_svg_icon("flower", SVG_FLOWER)
                    .height(52.0)
                    .icon_size(48.0)
                    .color(color)
                    .pixel_size(pixels);
                ui.minecraft_text("pixels")
                    .text(format!("{pixels}×{pixels}"))
                    .font_size(13.0);
            });
        }
    });
}
