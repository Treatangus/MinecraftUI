//! 皮肤预览、显示选项和 PNG 导入示例。

use std::sync::OnceLock;

use minecraftui::{
    Binding, MinecraftFilePickerResult, MinecraftSelectOption, MinecraftSkinPose,
    MinecraftSkinTexture, Signal, Ui,
};
use minecraftui_skia::decode_png_texture;

use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::{Preview, page::text_lines};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSkinViewer",
    group: Group::Data,
    icon: "add-player-white",
    supports_disabling: false,
    render: skin_viewer,
    properties: &[
        "skin",
        "slim",
        "scale",
        "pose",
        "show_second_layer",
        "interactive",
        "auto_rotate",
        "pitch",
        "yaw",
        "background",
        "transparent_background",
    ],
    events: &["on_view_change(FnMut((f32, f32)))"],
    dsl: r#"
let skin = MinecraftSkinTexture::sample();
let transparent = Signal::new(false);
let checked = transparent.clone();
ui.minecraft_skin_viewer("player", skin)
    .scale(6.0)
    .pose(MinecraftSkinPose::None)
    .auto_rotate(false)
    .background(0xff252b37)
    .transparent_background(Binding::from_reader(move || checked.get()))
    .interactive(true);
ui.minecraft_checkbox("transparent_background")
    .text("透明背景")
    .bind_checked(transparent);
"#,
};

fn skin_viewer(ui: &mut Ui, preview: &Preview) {
    let slim = Signal::new(false);
    let second_layer = Signal::new(true);
    let rotating = Signal::new(false);
    let transparent = Signal::new(false);
    let checked = transparent.clone();
    let preview_transparent = Binding::from_reader(move || checked.get());
    let scale = Signal::new(6_u8);
    let pose = Signal::new(Some("skin_pose_static".into()));
    let format = Signal::new(Some("skin_standard".into()));
    let custom = Signal::new(None::<(MinecraftSkinTexture, String)>);
    let failed = Signal::new(false);
    let view_model = (
        slim.clone(),
        second_layer.clone(),
        rotating.clone(),
        scale.clone(),
        pose.clone(),
        format.clone(),
        custom.clone(),
    );
    ui.scope("skin_preview", move |ui| {
        let (slim, second_layer, rotating, scale, pose, format, custom) = &view_model;
        let pose = match pose.get().as_deref() {
            Some("skin_pose_walk") => MinecraftSkinPose::Walk,
            Some("skin_pose_idle") => MinecraftSkinPose::Idle,
            _ => MinecraftSkinPose::None,
        };
        let format = match format.get().as_deref() {
            Some("skin_legacy") => 1,
            Some("skin_hd") => 2,
            _ => 0,
        };
        let slim = slim.get();
        let skin = custom
            .get()
            .map_or_else(|| demo_skin(slim, format), |(texture, _)| texture);
        ui.minecraft_skin_viewer("player", skin)
            .height(264.0)
            .background(0xff252b37)
            .transparent_background(preview_transparent.clone())
            .pose(pose)
            .slim(slim)
            .show_second_layer(second_layer.get())
            .auto_rotate(rotating.get())
            .scale(f32::from(scale.get()));
    });
    ui.minecraft_text("hint")
        .text(preview.text("skin_drag_hint"))
        .font_size(15.0);
    ui.minecraft_checkbox("transparent_background")
        .text(preview.text("skin_transparent_background"))
        .bind_checked(transparent);
    skin_file_controls(ui, preview, &custom, &failed, &slim);
    ui.minecraft_select("format", format)
        .label(preview.text("skin_format"))
        .options(skin_options(
            preview,
            ["skin_standard", "skin_legacy", "skin_hd"],
        ))
        .disabled(Binding::derive(move || custom.get().is_some()));
    ui.minecraft_checkbox("slim")
        .text(preview.text("skin_slim"))
        .bind_checked(slim);
    ui.minecraft_checkbox("second_layer")
        .text(preview.text("skin_second_layer"))
        .bind_checked(second_layer);
    ui.minecraft_checkbox("rotate")
        .text(preview.text("skin_auto_rotate"))
        .bind_checked(rotating);
    ui.minecraft_select("pose", pose)
        .label(preview.text("skin_pose"))
        .options(skin_options(
            preview,
            ["skin_pose_static", "skin_pose_idle", "skin_pose_walk"],
        ));
    let locale = preview.locale.clone();
    let value = scale.clone();
    ui.minecraft_text("scale_label")
        .text(Binding::derive(move || {
            let locale = locale.get();
            crate::locales::messages().format(
                locale,
                "skin_scale",
                &[("value", &locale.number(u32::from(value.get())))],
            )
        }));
    ui.minecraft_slider("scale").range(3..=12).bind_value(scale);
}

fn skin_file_controls(
    ui: &mut Ui,
    preview: &Preview,
    custom: &Signal<Option<(MinecraftSkinTexture, String)>>,
    failed: &Signal<bool>,
    slim: &Signal<bool>,
) {
    let picker = preview.picker.clone();
    let imported = custom.clone();
    let read_failed = failed.clone();
    ui.minecraft_button("import_skin")
        .text(preview.text("skin_import"))
        .on_activate(move |_| {
            let imported = imported.clone();
            let read_failed = read_failed.clone();
            picker.read_file(
                "image/png,.png",
                2 * 1024 * 1024,
                move |result| match result {
                    MinecraftFilePickerResult::Read { file, bytes } => {
                        if let Some(skin) = decode_skin(&bytes) {
                            imported.set(Some((skin, file.name)));
                            read_failed.set(false);
                        } else {
                            read_failed.set(true);
                        }
                    }
                    MinecraftFilePickerResult::Cancelled => {}
                    _ => {
                        read_failed.set(true);
                    }
                },
            );
        });

    let custom = custom.clone();
    let failed = failed.clone();
    let slim = slim.clone();
    let preview = preview.clone();
    ui.scope("skin_file_status", move |ui| {
        let width = preview.example_width() - 34.0;
        if let Some((_, name)) = custom.get() {
            ui.column("filename").content(|ui| {
                text_lines(ui, &name, width, 15.0, false);
            });
            let custom = custom.clone();
            let failed = failed.clone();
            ui.minecraft_button("reset_skin")
                .text(preview.text("skin_reset"))
                .on_activate(move |_| {
                    custom.set(None);
                    failed.set(false);
                });
        } else {
            let label = if slim.get() {
                "skin_default_alex"
            } else {
                "skin_default_steve"
            };
            ui.minecraft_text("filename")
                .text(preview.text(label))
                .font_size(15.0);
        }
        if failed.get() {
            let warning = preview.text("skin_import_failed").get();
            ui.column("file_error").content(|ui| {
                text_lines(ui, &warning, width, 15.0, false);
            });
        }
    });
}

fn skin_options(preview: &Preview, keys: [&'static str; 3]) -> Binding<Vec<MinecraftSelectOption>> {
    let locale = preview.locale.clone();
    Binding::derive(move || {
        let locale = locale.get();
        keys.into_iter()
            .map(|key| {
                MinecraftSelectOption::new(key, crate::locales::messages().message(locale, key))
            })
            .collect()
    })
}

fn decode_skin(bytes: &[u8]) -> Option<MinecraftSkinTexture> {
    let pixels = decode_png_texture(bytes, |width, height| {
        matches!((width, height), (64, 32 | 64) | (128, 128))
    })?;
    let (width, height) = pixels.size();
    MinecraftSkinTexture::from_rgba(width, height, pixels.pixels().clone()).ok()
}

fn demo_skin(slim: bool, format: usize) -> MinecraftSkinTexture {
    const STEVE: &[u8] = include_bytes!("../../../../../../../assets/skins/steve.png");
    const ALEX: &[u8] = include_bytes!("../../../../../../../assets/skins/alex.png");
    static SKINS: [[OnceLock<MinecraftSkinTexture>; 3]; 2] =
        [const { [const { OnceLock::new() }; 3] }; 2];
    SKINS[usize::from(slim)][format]
        .get_or_init(|| {
            let bytes = if slim { ALEX } else { STEVE };
            let texture = decode_png_texture(bytes, |width, height| (width, height) == (64, 64))
                .expect("内置标准皮肤必须为 64×64 PNG");
            let pixels = texture.pixels();
            let loaded = match format {
                1 => MinecraftSkinTexture::from_rgba(64, 32, pixels[..64 * 32 * 4].to_vec()),
                2 => {
                    let mut hd = Vec::with_capacity(128 * 128 * 4);
                    for row in 0..128 {
                        for column in 0..128 {
                            let index = (row / 2 * 64 + column / 2) * 4;
                            hd.extend_from_slice(&pixels[index..index + 4]);
                        }
                    }
                    MinecraftSkinTexture::from_rgba(128, 128, hd)
                }
                _ => MinecraftSkinTexture::from_rgba(64, 64, pixels.clone()),
            };
            loaded.expect("内置演示皮肤尺寸必须有效")
        })
        .clone()
}
