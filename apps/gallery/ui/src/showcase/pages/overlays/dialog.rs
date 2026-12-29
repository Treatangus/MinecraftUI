/*! 对话框、侧栏与按钮选项卡嵌套设置、表单和两种确认布局的演示入口。 */

use minecraftui::{
    Length, MinecraftIconSet, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftRadioGroupDirection, MinecraftRadioOption, MinecraftScrollbarPlacement,
    MinecraftTabItem, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::layers::{audio_rows, open_demo};

/** 对话框页的布局和交互属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDialog",
    group: Group::Overlays,
    icon: "image",
    supports_disabling: false,
    render: dialog_demo,
    properties: &[
        "bind_open",
        "show",
        "fullscreen",
        "leading_icon",
        "header_padding",
        "content_padding",
        "actions_padding",
        "actions_alignment",
        "show_close_button",
        "title",
        "text",
        "persistent",
        "surface_size",
        "close_on_overlay",
        "close_on_escape",
        "elevation",
        "title_content",
        "body_gap",
        "scroll_mode",
        "bind_body_offset",
        "content",
        "action_height",
        "stack_actions",
        "footer_divider",
        "footer_bevel",
        "actions",
        "base",
    ],
    events: &[
        "on_closed(FnMut(MinecraftDialogCloseReason))",
        "on_close_request(FnMut(MinecraftDialogCloseReason) -> bool)",
        "on_dismiss(FnMut())",
        "on_close(FnMut())",
    ],
    example: crate::examples::Example::file(include_str!("../../../dialogs/audio.rs")),
};

/** 提供普通、嵌套设置及确认对话框的演示入口。 */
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
    ui.button(preview.text("show_persistent_modal"))
        .on_activate(move |_| {
            settings.restore();
            open.set(true);
        });
    let saved = preview.feedback.dialog_settings.saved.clone();
    let label = preview.text("dialog_settings_saved");
    ui.view(move |ui| {
        if saved.get().is_some() {
            ui.text(label.clone()).font_size(14.0);
        }
    });

    for (label, stacked) in [
        ("dialog_confirm_horizontal", false),
        ("dialog_confirm_stacked", true),
    ] {
        let open = preview.feedback.dialog_confirmation.clone();
        let layout = preview.feedback.dialog_confirmation_stacked.clone();
        let accepted = preview.feedback.dialog_confirmation_accepted.clone();
        ui.key(format!("button:{}", label), |ui| {
            ui.button(preview.text(label))
                .disabled(preview.disabled())
                .on_activate(move |_| {
                    layout.set(stacked);
                    accepted.set(false);
                    open.set(true);
                });
        });
    }
    let accepted = preview.feedback.dialog_confirmation_accepted.clone();
    let message = preview.text("dialog_confirm_accepted");
    ui.view(move |ui| {
        if accepted.get() {
            ui.text(message.clone());
        }
    });
}

/** 常规设置页的本地化键。 */
const GENERAL: &str = "settings_general";
/** 音频设置页的本地化键。 */
const AUDIO: &str = "settings_audio";
/** 世界设置页的本地化键。 */
const WORLD: &str = "appbar_world";
/** 显示设置页的本地化键。 */
const DISPLAY: &str = "dialog_display";

/** 窗口旋转和分页会重新创建正文，表单值与各页滚动位置由弹窗共同持有。 */
#[derive(Clone)]
pub(in crate::showcase) struct MultiPageSettings {
    /** 是否显示多页设置对话框。 */
    pub open: Signal<bool>,
    /** 当前可见的设置页面标识。 */
    page: Signal<String>,
    /** 常规设置内当前选择的标签页。 */
    general_tab: Signal<String>,
    /** 草稿中的世界名称。 */
    name: Signal<String>,
    /** 待保存的游戏难度。 */
    difficulty: Signal<usize>,
    /** 是否显示坐标。 */
    coordinates: Signal<bool>,
    /** 是否启用粒子效果。 */
    particles: Signal<bool>,
    /** 显示设置中的视距值。 */
    distance: Signal<u8>,
    /** 四个通道的音量百分比。 */
    levels: [Signal<u8>; 4],
    /** 页内导航的逻辑滚动距离。 */
    navigation_offset: Signal<f32>,
    /** 世界设置页的逻辑滚动距离。 */
    world_offset: Signal<f32>,
    /** 显示设置页的逻辑滚动距离。 */
    display_offset: Signal<f32>,
    /** 音频设置页的逻辑滚动距离。 */
    audio_offset: Signal<f32>,
}

impl MultiPageSettings {
    /** 按传入音量建立独立表单，首次打开时各页从顶部显示。 */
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

/** 根据当前导航项切换对话框中的设置正文。 */
pub(in crate::showcase) fn multipage_body(ui: &mut Ui, preview: &Preview) {
    let settings = &preview.feedback.multipage;
    let available = (preview.viewport_size.get().0 - 24.0).min(640.0);
    let compact = available < 480.0 * preview.font_scale.get().max(1.0);
    /* 旋转时只收起侧栏文字，一级导航和右侧页面的身份保持稳定。 */
    ui.row().height(Length::Fill).content(|ui| {
        /* 侧栏紧贴对话框时自动共用左边框，右边框仍分隔导航和正文。 */
        ui.sidebar()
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
            .bind_scroll_offset(&settings.navigation_offset)
            .bind_selection(&settings.page);

        if settings.page.get() == AUDIO {
            let body = preview.clone();
            ui.main()
                .height(Length::Fill)
                .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                .bind_scroll_offset(&settings.audio_offset)
                .content(move |ui| audio_rows(ui, &body, &body.feedback.multipage.levels));
        } else {
            general_settings(ui, preview);
        }
    });
}

/** 构建多页对话框的常规设置。 */
fn general_settings(ui: &mut Ui, preview: &Preview) {
    let body = preview.clone();
    ui.button_tabs()
        .height(Length::Fill)
        .padding(12.0)
        .items(vec![
            MinecraftTabItem::new(WORLD, preview.text(WORLD)),
            MinecraftTabItem::new(DISPLAY, preview.text(DISPLAY)),
        ])
        .bind_selection(&preview.feedback.multipage.general_tab)
        .content(move |key, ui| {
            let settings = &body.feedback.multipage;
            let world = key == WORLD;
            let offset = if world {
                &settings.world_offset
            } else {
                &settings.display_offset
            };
            /* 按钮选项卡固定在顶部，各子页使用独立的无框滚动区域。 */
            let content = body.clone();
            ui.key(format!("main:{}", key), |ui| {
                ui.main()
                    .height(Length::Fill)
                    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                    .bind_scroll_offset(offset)
                    .content(move |ui| {
                        if world {
                            world_settings(ui, &content);
                        } else {
                            display_settings(ui, &content);
                        }
                    });
            });
        });
}

/** 构建多页对话框的世界设置。 */
fn world_settings(ui: &mut Ui, preview: &Preview) {
    let settings = &preview.feedback.multipage;
    let name = settings.name.clone();
    ui.column().padding((12., 6.)).gap(4.).content(|ui| {
        ui.text(preview.text("dialog_world_name")).wrap(true);
        ui.text_field()
            .accessibility_label(preview.text("dialog_world_name"))
            .bind_text(name);
    });
    ui.radio_group()
        .label(preview.text("dropdown"))
        .direction(MinecraftRadioGroupDirection::Vertical)
        .options(vec![
            MinecraftRadioOption::new(0, preview.text("option_easy")),
            MinecraftRadioOption::new(1, preview.text("option_normal")),
            MinecraftRadioOption::new(2, preview.text("option_hard")),
        ])
        .bind_selection(&settings.difficulty);
}

/** 构建多页对话框的显示设置。 */
fn display_settings(ui: &mut Ui, preview: &Preview) {
    let settings = &preview.feedback.multipage;
    for (key, checked) in [
        ("checkbox", settings.coordinates.clone()),
        ("dialog_particles", settings.particles.clone()),
    ] {
        ui.key(key, |ui| {
            crate::settings::switch_item(ui, preview.text(key), None, &checked, false, |_| {});
        });
    }
    let distance = settings.distance.clone();
    ui.column().padding((12., 6.)).gap(4.).content(|ui| {
        ui.text(crate::locales::level(
            &preview.locale,
            "dialog_render_distance",
            &distance,
        ))
        .wrap(true);
        ui.slider().frame(false).segments(4).bind_value(distance);
    });
}
