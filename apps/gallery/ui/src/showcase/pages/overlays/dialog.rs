//! 对话框、侧栏与按钮选项卡嵌套设置、表单和两种确认布局的演示入口。

use minecraftui::{
    Length, MinecraftIconSet, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftRadioGroupDirection, MinecraftRadioOption, MinecraftScrollbarPlacement,
    MinecraftTabItem, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::{audio_rows, open_demo};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDialog",
    group: Group::Overlays,
    icon: "image",
    supports_disabling: false,
    render: dialog_demo,
    properties: &[
        "title",
        "text",
        "persistent",
        "surface_size",
        "show_close",
        "close_on_overlay",
        "close_on_escape",
        "elevation",
        "title_content",
        "body_padding",
        "body_gap",
        "scroll_mode",
        "bind_body_offset",
        "content",
        "action_height",
        "stack_actions",
        "action_padding",
        "footer_divider",
        "footer_bevel",
        "actions",
        "base",
    ],
    events: &["on_dismiss(FnMut())", "on_close(FnMut())"],
    dsl: r#"
let open = Signal::new(true);
let viewport = (700.0_f32, 500.0_f32);
let page = Signal::new("general".to_owned());
let tab = Signal::new("world".to_owned());
let name = Signal::new("Overworld".to_owned());
let particles = Signal::new(true);
let volume = Signal::new(50_u8);
let world_offset = Signal::new(0.0);
let display_offset = Signal::new(0.0);
let audio_offset = Signal::new(0.0);
ui.minecraft_dialog("settings", open, viewport)
    .title("Settings")
    .surface_size(640.0, 460.0)
    .border_collapse(BorderCollapse::Auto)
    .scroll_mode(MinecraftDialogScrollMode::Disabled)
    .body_padding(0.0.into())
    .footer_bevel(true)
    .content(move |ui| {
        ui.row("pages").height(Length::Fill).content(|ui| {
            ui.minecraft_sidebar("navigation")
                .width(Length::Auto)
                .max_width(156.0)
                .height(Length::Fill)
                .compact(viewport.0 - 24.0 < 480.0)
                .items(vec![
                    MinecraftListItem::new("general", "General")
                        .icon(MinecraftIconSet::Normal, "settings"),
                    MinecraftListItem::new("audio", "Audio")
                        .icon(MinecraftIconSet::Color, "sound-block"),
                ])
                .selection_style(MinecraftListSelectionStyle::LeadingAccent)
                .bind_selection(page.clone());
            if page.get() == "audio" {
                let volume = volume.clone();
                ui.minecraft_main("audio")
                    .height(Length::Fill)
                    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                    .bind_scroll_offset(audio_offset.clone())
                    .content(move |ui| {
                        ui.minecraft_slider("volume").bind_value(volume.clone());
                    });
                return;
            }
            let (name, particles) = (name.clone(), particles.clone());
            let offsets = (world_offset.clone(), display_offset.clone());
            ui.minecraft_button_tabs("general")
                .height(Length::Fill)
                .padding(12.0)
                .items(vec![
                    MinecraftTabItem::new("world", "World"),
                    MinecraftTabItem::new("display", "Display"),
                ])
                .bind_selection(tab.clone())
                .content(move |key, ui| {
                    let world = key == "world";
                    let offset = if world { &offsets.0 } else { &offsets.1 };
                    let (name, particles) = (name.clone(), particles.clone());
                    ui.minecraft_main(key)
                        .height(Length::Fill)
                        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                        .bind_scroll_offset(offset.clone())
                        .content(move |ui| {
                            if world {
                                ui.minecraft_text_field("name").bind_text(name.clone());
                            } else {
                                ui.minecraft_switch("particles")
                                    .text("Particles")
                                    .bind_checked(particles.clone());
                            }
                        });
                });
        });
    })
    .actions(|dialog, ui| {
        ui.minecraft_button("done").text("Done").on_activate(move |_| {
            dialog.close();
        });
    });
"#,
};

fn dialog_demo(ui: &mut Ui, preview: &Preview) {
    open_demo(ui, preview, "show_modal", &preview.feedback.dialog);
    open_demo(ui, preview, "dialog_audio", &preview.feedback.audio_dialog);
    open_demo(
        ui,
        preview,
        "dialog_multipage",
        &preview.feedback.multipage.open,
    );
    let settings = preview.feedback.dialog_settings.clone();
    let open = preview.feedback.persistent_dialog.clone();
    ui.minecraft_button("settings")
        .text(preview.text("show_persistent_modal"))
        .on_activate(move |_| {
            settings.restore();
            open.set(true);
        });
    let saved = preview.feedback.dialog_settings.saved.clone();
    let label = preview.text("dialog_settings_saved");
    ui.scope("saved", move |ui| {
        if saved.get().is_some() {
            ui.minecraft_text("result")
                .text(label.clone())
                .font_size(14.0);
        }
    });

    for (label, stacked) in [
        ("dialog_confirm_horizontal", false),
        ("dialog_confirm_stacked", true),
    ] {
        let open = preview.feedback.dialog_confirmation.clone();
        let layout = preview.feedback.dialog_confirmation_stacked.clone();
        let accepted = preview.feedback.dialog_confirmation_accepted.clone();
        ui.minecraft_button(label)
            .text(preview.text(label))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                layout.set(stacked);
                accepted.set(false);
                open.set(true);
            });
    }
    let accepted = preview.feedback.dialog_confirmation_accepted.clone();
    let message = preview.text("dialog_confirm_accepted");
    ui.scope("confirmation_result", move |ui| {
        if accepted.get() {
            ui.minecraft_text("message").text(message.clone());
        }
    });
}

const GENERAL: &str = "settings_general";
const AUDIO: &str = "settings_audio";
const WORLD: &str = "appbar_world";
const DISPLAY: &str = "dialog_display";

/// 窗口旋转和分页会重新创建正文，表单值与各页滚动位置由弹窗共同持有。
#[derive(Clone)]
pub(in crate::showcase) struct MultiPageSettings {
    pub open: Signal<bool>,
    page: Signal<String>,
    general_tab: Signal<String>,
    name: Signal<String>,
    difficulty: Signal<usize>,
    coordinates: Signal<bool>,
    particles: Signal<bool>,
    distance: Signal<u8>,
    levels: [Signal<u8>; 4],
    navigation_offset: Signal<f32>,
    world_offset: Signal<f32>,
    display_offset: Signal<f32>,
    audio_offset: Signal<f32>,
}

impl MultiPageSettings {
    pub(in crate::showcase) fn new(levels: [u8; 4]) -> Self {
        Self {
            open: Signal::new(false),
            page: Signal::new(GENERAL.to_owned()),
            general_tab: Signal::new(WORLD.to_owned()),
            name: Signal::new("Overworld".to_owned()),
            difficulty: Signal::new(1),
            coordinates: Signal::new(false),
            particles: Signal::new(true),
            distance: Signal::new(50),
            levels: levels.map(Signal::new),
            navigation_offset: Signal::new(0.0),
            world_offset: Signal::new(0.0),
            display_offset: Signal::new(0.0),
            audio_offset: Signal::new(0.0),
        }
    }
}

pub(in crate::showcase) fn multipage_body(ui: &mut Ui, preview: &Preview) {
    let settings = &preview.feedback.multipage;
    let available = (preview.viewport_size.get().0 - 24.0).min(640.0);
    let compact = available < 480.0 * preview.font_scale.get().max(1.0);
    // 旋转时只收起侧栏文字，一级导航和右侧页面的身份保持稳定。
    ui.row("settings").height(Length::Fill).content(|ui| {
        // 侧栏紧贴对话框时自动共用左边框，右边框仍分隔导航和正文。
        ui.minecraft_sidebar("navigation")
            .width(Length::Auto)
            .max_width(156.0)
            .height(Length::Fill)
            .compact(compact)
            .items(vec![
                MinecraftListItem::new(GENERAL, preview.text(GENERAL))
                    .icon(MinecraftIconSet::Normal, "settings"),
                MinecraftListItem::new(AUDIO, preview.text(AUDIO))
                    .icon(MinecraftIconSet::Color, "sound-block"),
            ])
            .selection_style(MinecraftListSelectionStyle::LeadingAccent)
            .bind_scroll_offset(settings.navigation_offset.clone())
            .bind_selection(settings.page.clone());

        if settings.page.get() == AUDIO {
            let body = preview.clone();
            ui.minecraft_main("audio")
                .height(Length::Fill)
                .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                .bind_scroll_offset(settings.audio_offset.clone())
                .content(move |ui| audio_rows(ui, &body, &body.feedback.multipage.levels));
        } else {
            general_settings(ui, preview);
        }
    });
}

fn general_settings(ui: &mut Ui, preview: &Preview) {
    let body = preview.clone();
    ui.minecraft_button_tabs("general")
        .height(Length::Fill)
        .padding(12.0)
        .items(vec![
            MinecraftTabItem::new(WORLD, preview.text(WORLD)),
            MinecraftTabItem::new(DISPLAY, preview.text(DISPLAY)),
        ])
        .bind_selection(preview.feedback.multipage.general_tab.clone())
        .content(move |key, ui| {
            let settings = &body.feedback.multipage;
            let world = key == WORLD;
            let offset = if world {
                &settings.world_offset
            } else {
                &settings.display_offset
            };
            // 按钮选项卡固定在顶部，各子页使用独立的无框滚动区域。
            let content = body.clone();
            ui.minecraft_main(key)
                .height(Length::Fill)
                .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                .bind_scroll_offset(offset.clone())
                .content(move |ui| {
                    if world {
                        world_settings(ui, &content);
                    } else {
                        display_settings(ui, &content);
                    }
                });
        });
}

fn world_settings(ui: &mut Ui, preview: &Preview) {
    let settings = &preview.feedback.multipage;
    let name = settings.name.clone();
    ui.minecraft_setting_item("world")
        .title(preview.text("dialog_world_name"))
        .content(move |ui| {
            ui.minecraft_text_field("name").bind_text(name.clone());
        });
    ui.minecraft_radio_group("difficulty")
        .label(preview.text("dropdown"))
        .direction(MinecraftRadioGroupDirection::Vertical)
        .options(vec![
            MinecraftRadioOption::new(0, preview.text("option_easy")),
            MinecraftRadioOption::new(1, preview.text("option_normal")),
            MinecraftRadioOption::new(2, preview.text("option_hard")),
        ])
        .bind_selection(settings.difficulty.clone());
}

fn display_settings(ui: &mut Ui, preview: &Preview) {
    let settings = &preview.feedback.multipage;
    for (key, checked) in [
        ("checkbox", settings.coordinates.clone()),
        ("dialog_particles", settings.particles.clone()),
    ] {
        ui.minecraft_setting_item(key)
            .title(preview.text(key))
            .trailing(move |ui| {
                ui.minecraft_switch("toggle")
                    .frame(false)
                    .bind_checked(checked.clone());
            });
    }
    let distance = settings.distance.clone();
    ui.minecraft_setting_item("distance")
        .title(crate::locales::level(
            &preview.locale,
            "dialog_render_distance",
            &distance,
        ))
        .divider(false)
        .content(move |ui| {
            ui.minecraft_slider("level")
                .frame(false)
                .segments(4)
                .bind_value(distance.clone());
        });
}
