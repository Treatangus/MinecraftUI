/*! 命名图标、尺寸及 SVG 像素化示例。 */

use minecraftui::{MinecraftIconSet, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 用于对照不同像素化尺寸的花朵矢量路径。 */
const SVG_FLOWER: &str = "M12 2C17 2 18 9 14 10C20 7 24 11 21 15C19 18 15 15 14 14C19 19 15 24 11 22C8 21 9 16 10 14C6 19 0 17 2 12C3 9 7 9 10 10C6 7 8 2 12 2Z";

/** 图标页的资源和尺寸属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftIcon",
    group: Group::Basic,
    icon: "star",
    supports_disabling: false,
    render: icon,
    properties: &["icon_size", "color", "view_box", "pixel_size"],
    events: &[],
    example: sample!(basic::icon),
};

/** 演示按名称展示不同尺寸的图标。 */
fn icon(ui: &mut Ui, preview: &Preview) {
    let key = MinecraftIconSet::Key
        .names()
        .next()
        .expect("按键图标库至少提供一个图标");
    ui.row().gap(8.0).content(|ui| {
        ui.icon_from_set(MinecraftIconSet::Normal, "menu")
            .icon_size(24.0);
        ui.icon_from_set(MinecraftIconSet::Color, "work-bench")
            .icon_size(32.0);
        ui.icon_from_set(MinecraftIconSet::Key, key).icon_size(28.0);
        ui.icon_from_set(MinecraftIconSet::Normal, "home")
            .icon_size(28.0)
            .color(0xff81ca65);
    });
    ui.text(preview.text("demo_sizes")).font_size(17.0);
    ui.row().gap(8.0).content(|ui| {
        for size in [24, 36, 48, 72] {
            ui.key(format!("column:{}", size), |ui| {
                ui.column().gap(4.0).content(|ui| {
                    let name = if size == 72 {
                        "mc-key-space"
                    } else {
                        "mc-plus"
                    };
                    ui.icon(name).height(72.0).icon_size(size as f32);
                    ui.text(size.to_string()).font_size(13.0);
                });
            });
        }
    });
    ui.text(preview.text("icon_pixel_sizes")).font_size(17.0);
    pixel_icons(ui);
}

/** 将同一矢量路径按不同像素密度显示。 */
pub(in crate::showcase) fn pixel_icons(ui: &mut Ui) {
    ui.row().gap(8.0).content(|ui| {
        for (pixels, color) in [
            (8, 0xff7bd6f2),
            (16, 0xffffae66),
            (24, 0xff8bdb7c),
            (32, 0xffff8da9),
        ] {
            ui.key(format!("column:{}", pixels), |ui| {
                ui.column().gap(6.0).content(|ui| {
                    ui.svg_icon(SVG_FLOWER)
                        .height(52.0)
                        .icon_size(48.0)
                        .color(color)
                        .pixel_size(pixels);
                    ui.text(format!("{pixels}×{pixels}")).font_size(13.0);
                });
            });
        }
    });
}
