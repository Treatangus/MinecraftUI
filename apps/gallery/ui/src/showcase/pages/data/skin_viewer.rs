/*! 皮肤预览、显示选项和 PNG 导入示例。 */

use std::sync::OnceLock;

use minecraftui::{
    Binding, MinecraftFilePicker, MinecraftFilePickerResult, MinecraftSelectOption,
    MinecraftSkinPose, MinecraftSkinTexture, Signal, Ui,
};

use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::{Preview, page::text_lines};

/** 皮肤预览页的纹理和交互属性。 */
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
    example: sample!(data::skin_viewer),
};

/** 当前导入结果。错误提示和最后成功的纹理作为同一次请求一起交付。 */
#[derive(Clone, Default, PartialEq)]
struct Import {
    /** 最后一次成功导入的纹理和用于展示的文件名。 */
    selected: Option<(MinecraftSkinTexture, String)>,
    /** 最近一次选择是否因读取或解码错误而失败。 */
    failed: bool,
}

/** 保留视角相关选项，按钮和选择框只修改自己负责的值。 */
fn skin_viewer(ui: &mut Ui, preview: &Preview) {
    let slim = ui.state(false);
    let second_layer = ui.state(true);
    let rotating = ui.state(false);
    let transparent = ui.state(false);
    let preview_transparent = Binding::from(&transparent);
    let scale = ui.state(6_u8);
    let pose = ui.state(Some("skin_pose_static".into()));
    let format = ui.state(Some("skin_standard".into()));
    let custom = ui.state(Import::default());
    let view_model = (
        slim.clone(),
        second_layer.clone(),
        rotating.clone(),
        scale.clone(),
        pose.clone(),
        format.clone(),
        custom.clone(),
    );
    ui.view(move |ui| {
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
            .selected
            .map_or_else(|| demo_skin(slim, format), |(texture, _)| texture);
        ui.skin_viewer(skin)
            .height(264.0)
            .background(0xff252b37)
            .transparent_background(preview_transparent.clone())
            .pose(pose)
            .slim(slim)
            .show_second_layer(second_layer.get())
            .auto_rotate(rotating.get())
            .scale(f32::from(scale.get()));
    });
    ui.text(preview.text("skin_drag_hint")).font_size(15.0);
    ui.checkbox()
        .text(preview.text("skin_transparent_background"))
        .bind_checked(transparent);
    skin_file_controls(ui, preview, &custom, &slim);
    ui.select()
        .bind_value(format)
        .label(preview.text("skin_format"))
        .options(skin_options(
            preview,
            ["skin_standard", "skin_legacy", "skin_hd"],
        ))
        .disabled(Binding::derive(move || custom.get().selected.is_some()));
    ui.checkbox()
        .text(preview.text("skin_slim"))
        .bind_checked(slim);
    ui.checkbox()
        .text(preview.text("skin_second_layer"))
        .bind_checked(second_layer);
    ui.checkbox()
        .text(preview.text("skin_auto_rotate"))
        .bind_checked(rotating);
    ui.select()
        .bind_value(pose)
        .label(preview.text("skin_pose"))
        .options(skin_options(
            preview,
            ["skin_pose_static", "skin_pose_idle", "skin_pose_walk"],
        ));
    let locale = preview.locale.clone();
    let value = scale.clone();
    ui.text(Binding::derive(move || {
        let locale = locale.get();
        crate::locales::messages().format(
            locale,
            "skin_scale",
            &[("value", &locale.number(u32::from(value.get())))],
        )
    }));
    ui.slider().range(3..=12).bind_value(scale);
}

/** 文件回传只握有本次挂载的弱投递权。切换页面、取消或重置后不再改动视图。 */
fn skin_file_controls(
    ui: &mut Ui,
    preview: &Preview,
    custom: &Signal<Import>,
    slim: &Signal<bool>,
) {
    let picker = ui.require::<MinecraftFilePicker>();
    let requests = ui.reply_to(custom);
    let pending = requests.clone();
    let current = custom.clone();
    ui.button(preview.text("skin_import"))
        .on_activate(move |_| {
            let Some(reply) = pending.begin_independent() else {
                return;
            };
            let previous = current.peek().selected;
            picker.read_file(
                "image/png,.png",
                MinecraftSkinTexture::MAX_PNG_BYTES,
                move |result| {
                    if !reply.is_pending() {
                        return;
                    }
                    let loaded = match result {
                        MinecraftFilePickerResult::Read { file, bytes } => {
                            MinecraftSkinTexture::from_png(&bytes)
                                .ok()
                                .map(|skin| (skin, file.name))
                        }
                        MinecraftFilePickerResult::Cancelled => return,
                        _ => None,
                    };
                    reply.send(Import {
                        failed: loaded.is_none(),
                        selected: loaded.or(previous),
                    });
                },
            );
        });

    let custom = custom.clone();
    let slim = slim.clone();
    let preview = preview.clone();
    ui.view(move |ui| {
        let width = preview.example_width() - 34.0;
        let result = custom.get();
        if let Some((_, name)) = result.selected {
            ui.column().content(|ui| {
                text_lines(ui, &name, width, 15.0, false);
            });
            let custom = custom.clone();
            let requests = requests.clone();
            ui.button(preview.text("skin_reset")).on_activate(move |_| {
                requests.cancel();
                custom.set(Import::default());
            });
        } else {
            let label = if slim.get() {
                "skin_default_alex"
            } else {
                "skin_default_steve"
            };
            ui.text(preview.text(label)).font_size(15.0);
        }
        if result.failed {
            let warning = preview.text("skin_import_failed").get();
            ui.column().content(|ui| {
                text_lines(ui, &warning, width, 15.0, false);
            });
        }
    });
}

/** 提供示例皮肤选择和 PNG 导入操作。 */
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

/** 两种标准皮肤各解码一次，再按需生成旧版和高清演示纹理。 */
fn demo_skin(slim: bool, format: usize) -> MinecraftSkinTexture {
    /** 内置标准体型的皮肤图片。 */
    const STEVE: &[u8] = include_bytes!("../../../../../../../assets/skins/steve.png");
    /** 内置纤细体型的皮肤图片。 */
    const ALEX: &[u8] = include_bytes!("../../../../../../../assets/skins/alex.png");
    /** 皮肤选择器中的示例资源清单。 */
    static SKINS: [[OnceLock<MinecraftSkinTexture>; 3]; 2] =
        [const { [const { OnceLock::new() }; 3] }; 2];
    SKINS[usize::from(slim)][format]
        .get_or_init(|| {
            if format == 0 {
                return MinecraftSkinTexture::from_png(if slim { ALEX } else { STEVE })
                    .expect("内置标准皮肤必须为有效 PNG");
            }
            let standard = demo_skin(slim, 0);
            assert_eq!(standard.size(), (64, 64));
            let pixels = standard.as_rgba();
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
                _ => unreachable!("演示格式只有标准、旧版和高清"),
            };
            loaded.expect("内置演示皮肤尺寸必须有效")
        })
        .clone()
}
