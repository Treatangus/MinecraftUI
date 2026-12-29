/*! 头像的尺寸、图片和样式示例。 */

use minecraftui::{MinecraftAvatarSize, MinecraftAvatarVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 头像页的图片来源和样式属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAvatar",
    group: Group::Data,
    icon: "players",
    supports_disabling: false,
    render: avatar,
    properties: &[
        "text",
        "icon",
        "icon_size",
        "src",
        "alt",
        "variant",
        "size",
        "color",
        "rounded",
        "elevation",
    ],
    events: &["on_activate(FnMut(InputSource))"],
    example: sample!(data::avatar),
};

/** 展示头像的不同尺寸、图片和外观。 */
fn avatar(ui: &mut Ui, preview: &Preview) {
    /** 用于演示头像显示的内置 PNG 图片。 */
    const AVATAR: &[u8] = include_bytes!("../../images/avatar-demo.png");
    let sizes = [
        ("size_small", MinecraftAvatarSize::Small, "MC"),
        ("size_medium", MinecraftAvatarSize::Middle, "AB"),
        ("size_large", MinecraftAvatarSize::Large, "CD"),
        ("avatar_extra_large", MinecraftAvatarSize::XLarge, "EF"),
    ];
    avatar_heading(ui, preview, "demo_sizes");
    for (index, sizes) in sizes
        .chunks(if preview.example_width() >= 320.0 {
            4
        } else {
            2
        })
        .enumerate()
    {
        ui.key(format!("size_row_{index}"), |ui| {
            ui.row().gap(6.0).content(|ui| {
                for (key, preset, text) in sizes.iter().copied() {
                    ui.key(format!("avatar:{}", key), |ui| {
                        ui.avatar().text(text).size(preset);
                    });
                }
            });
        });
    }
    avatar_heading(ui, preview, "avatar_images");
    ui.row().gap(8.0).content(|ui| {
        for (id, radius) in [("square", 0.0), ("round", 32.0)] {
            ui.key(format!("avatar:{}", id), |ui| {
                ui.avatar()
                    .size(MinecraftAvatarSize::Large)
                    .src(AVATAR)
                    .alt(preview.text("avatar_images"))
                    .rounded(radius);
            });
        }
    });
    avatar_heading(ui, preview, "avatar_variants");
    for (index, variants) in [
        [
            MinecraftAvatarVariant::Elevated,
            MinecraftAvatarVariant::Flat,
            MinecraftAvatarVariant::Tonal,
        ],
        [
            MinecraftAvatarVariant::Outlined,
            MinecraftAvatarVariant::Text,
            MinecraftAvatarVariant::Plain,
        ],
    ]
    .into_iter()
    .enumerate()
    {
        ui.key(format!("variant_row_{index}"), |ui| {
            ui.row().gap(8.0).content(|ui| {
                for (index, variant) in variants.into_iter().enumerate() {
                    ui.key(format!("avatar:{}", index), |ui| {
                        ui.avatar()
                            .text("A")
                            .size(MinecraftAvatarSize::Small)
                            .variant(variant);
                    });
                }
            });
        });
    }
    avatar_heading(ui, preview, "avatar_icons");
    ui.row().gap(8.0).content(|ui| {
        for ((key, preset, _), icon_size) in sizes.into_iter().zip([16.0, 24.0, 32.0]) {
            ui.key(format!("avatar:{}", key), |ui| {
                ui.avatar()
                    .icon("players")
                    .icon_size(icon_size)
                    .color(0xff3c8527)
                    .size(preset);
            });
        }
    });
    avatar_heading(ui, preview, "avatar_radius");
    ui.row().gap(8.0).content(|ui| {
        ui.avatar()
            .icon("world")
            .size((42.0, 42.0))
            .rounded(0.0)
            .color(0xff356c45);
        ui.avatar()
            .text("UI")
            .size((52.0, 52.0))
            .rounded(8.0)
            .color(0xff7041a1);
        ui.avatar()
            .text("MC")
            .size((62.0, 62.0))
            .rounded(31.0)
            .color(0xff3c6cc5);
    });
}

/** 显示头像示例的分组标题。 */
fn avatar_heading(ui: &mut Ui, preview: &Preview, key: &'static str) {
    ui.key(format!("text:{}", key), |ui| {
        ui.text(preview.text(key)).font_size(17.0);
    });
}
