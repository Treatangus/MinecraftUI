/*! 由 Gallery 根节点承载的演示覆盖层和共用状态。 */

use minecraftui::{
    Binding, BorderCollapse, MinecraftButtonVariant, MinecraftDialogScrollMode, MinecraftIconSet,
    MinecraftOverlayLocation, Signal, Ui,
};

use super::pages::overlays::dialog::{MultiPageSettings, multipage_body};
use super::{Preview, shell::responsive};
use crate::views::audio::{AUDIO_DEFAULTS, audio_fields};

/** 属于当前窗口的弹窗和反馈演示状态。 */
#[derive(Clone)]
pub(super) struct Feedback {
    /** 是否显示示例遮罩。 */
    pub overlay: Signal<bool>,
    /** 是否打开抽屉。 */
    pub drawer: Signal<bool>,
    /** 是否打开标准对话框。 */
    pub dialog: Signal<bool>,
    /** 是否打开自定义音量对话框。 */
    pub audio_dialog: Signal<bool>,
    /** 音量表单上次保存的四个通道百分比。 */
    audio_levels: Signal<[u8; 4]>,
    /** 多页设置对话框独立保存的导航与表单状态。 */
    pub multipage: MultiPageSettings,
    /** 是否显示限制外部关闭的对话框。 */
    pub persistent_dialog: Signal<bool>,
    /** 允许取消或确认的世界配置草稿。 */
    pub(super) dialog_settings: DialogSettings,
    /** 是否显示对话框内的二次确认。 */
    pub(super) dialog_confirmation: Signal<bool>,
    /** 二次确认的操作按钮是否纵向排列。 */
    pub(super) dialog_confirmation_stacked: Signal<bool>,
    /** 最近一次二次确认是否被接受。 */
    pub(super) dialog_confirmation_accepted: Signal<bool>,
    /** 是否打开通用确认框。 */
    pub confirm: Signal<bool>,
    /** 是否演示确认按钮的自适应布局。 */
    pub confirm_adaptive: Signal<bool>,
    /** 是否显示可手动取消的加载层。 */
    pub mask: Signal<bool>,
    /** 记录确认操作后用于显示结果的状态。 */
    pub confirmed: Signal<bool>,
}

impl Feedback {
    /** 以关闭所有临时界面的初值建立独立演示状态。 */
    pub(super) fn new() -> Self {
        Self {
            overlay: Signal::new(false),
            drawer: Signal::new(false),
            dialog: Signal::new(false),
            audio_dialog: Signal::new(false),
            audio_levels: Signal::new(AUDIO_DEFAULTS),
            multipage: MultiPageSettings::new(AUDIO_DEFAULTS),
            persistent_dialog: Signal::new(false),
            dialog_settings: DialogSettings::new(),
            dialog_confirmation: Signal::new(false),
            dialog_confirmation_stacked: Signal::new(false),
            dialog_confirmation_accepted: Signal::new(false),
            confirm: Signal::new(false),
            confirm_adaptive: Signal::new(false),
            mask: Signal::new(false),
            confirmed: Signal::new(false),
        }
    }
}

/** 对话框当前编辑的草稿以及上次已保存的选项。 */
#[derive(Clone)]
pub(super) struct DialogSettings {
    /** 正在编辑的世界名称。 */
    name: Signal<String>,
    /** 是否显示粒子效果。 */
    particles: Signal<bool>,
    /** 当前视距选项。 */
    distance: Signal<u8>,
    /** 最近一次成功保存的名称、粒子和视距，首次打开时为空。 */
    pub(super) saved: Signal<Option<(String, bool, u8)>>,
}

impl DialogSettings {
    /** 以示例世界默认选项创建未保存的草稿。 */
    fn new() -> Self {
        Self {
            name: Signal::new(String::from("Overworld")),
            particles: Signal::new(true),
            distance: Signal::new(50),
            saved: Signal::new(None),
        }
    }

    /** 打开时从上次保存值重新建立草稿，丢弃取消的修改。 */
    pub(super) fn restore(&self) {
        /* 每次打开从已保存的配置开始，取消的输入不会带到下一次。 */
        let (name, particles, distance) = self
            .saved
            .peek()
            .unwrap_or_else(|| (String::from("Overworld"), true, 50));
        self.name.set(name);
        self.particles.set(particles);
        self.distance.set(distance);
    }

    /** 将当前编辑值一起保存供下次打开使用。 */
    fn save(&self) {
        self.saved.set(Some((
            self.name.peek(),
            self.particles.peek(),
            self.distance.peek(),
        )));
    }
}

/** 添加通过信号打开浮层示例的按钮。 */
pub(super) fn open_demo(ui: &mut Ui, preview: &Preview, label: &'static str, state: &Signal<bool>) {
    let open = state.clone();
    ui.key(format!("button:{}", label), |ui| {
        ui.button(preview.text(label))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                open.set(true);
            });
    });
}

/** 页面和全局弹层按显示顺序并列声明。临时层由当前窗口负责摆放与输入隔离。 */
pub(super) fn layers(ui: &mut Ui, preview: &Preview) {
    responsive(ui, preview);
    overlay(ui, preview);
    drawer(ui, preview);
    dialog(ui, preview);
    multipage_dialog(ui, preview);
    crate::dialogs::audio::audio_dialog(
        ui,
        &preview.feedback.audio_dialog,
        &preview.locale,
        &preview.feedback.audio_levels,
    );
    persistent_dialog(ui, preview);
    confirmation_dialog(ui, preview);
    confirm(ui, preview);

    let cancel = preview.feedback.mask.clone();
    ui.loading_mask()
        .bind_open(&preview.feedback.mask)
        .text(preview.text("loading"))
        .scrim_opacity(0.88)
        .cancel_action(preview.text("cancel"), move || {
            cancel.set(false);
        });
}

/** 挂载确认框并显示用户决定。 */
fn confirm(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let confirmed = preview.feedback.confirmed.clone();
    let adaptive = preview.feedback.confirm_adaptive.get();
    ui.confirm()
        .bind_open(&preview.feedback.confirm)
        .title(preview.text(if adaptive {
            "confirm_adaptive"
        } else {
            "show_confirm"
        }))
        .surface_size(if adaptive { 380.0 } else { 344.0 }, 200.0)
        .confirm_text(preview.text(if adaptive {
            "dialog_confirm_title"
        } else {
            "confirm"
        }))
        .cancel_text(preview.text("cancel"))
        .danger(!adaptive)
        .show_close_button(adaptive)
        .on_confirm(move || {
            confirmed.set(true);
        })
        .content(move |ui| {
            ui.text(content.text("confirm_body")).wrap(true);
        });
}

/** 构建带确认操作的对话框示例。 */
fn confirmation_dialog(ui: &mut Ui, preview: &Preview) {
    let accepted = preview.feedback.dialog_confirmation_accepted.clone();
    let stacked = preview.feedback.dialog_confirmation_stacked.get();
    let (height, footer_height) = if stacked {
        (250.0, 120.0)
    } else {
        (198.0, 68.0)
    };
    let close_label = preview.text("close");
    let confirm_label = preview.text("confirm");
    ui.dialog()
        .bind_open(&preview.feedback.dialog_confirmation)
        .title(preview.text("dialog_confirm_title"))
        .text(preview.text("confirm_body"))
        .show_close_button(false)
        .persistent(true)
        .surface_size(352.0, height)
        .action_height(footer_height)
        .stack_actions(stacked)
        .actions_padding(12.0)
        .footer_bevel(true)
        .actions(move |dialog, ui| {
            let accepted = accepted.clone();
            let close = dialog.clone();
            ui.button(close_label.clone())
                .height(44.0)
                .on_activate(move |_| close.close());
            ui.button(confirm_label.clone())
                .height(44.0)
                .variant(MinecraftButtonVariant::Primary)
                .on_activate(move |_| {
                    accepted.set(true);
                    dialog.close();
                });
        });
}

/** 演示限制外部关闭的持久对话框。 */
fn persistent_dialog(ui: &mut Ui, preview: &Preview) {
    let (title, body, actions) = (preview.clone(), preview.clone(), preview.clone());
    let settings = preview.feedback.dialog_settings.clone();
    let draft = settings.clone();
    ui.dialog()
        .bind_open(&preview.feedback.persistent_dialog)
        .persistent(true)
        .show_close_button(false)
        .surface_size(420.0, 420.0)
        .content_padding(12.0)
        .body_gap(10.0)
        .action_height(62.0)
        .actions_padding(8.0)
        .title_content(move |ui| {
            ui.row().gap(8.0).content(|ui| {
                ui.icon_from_set(MinecraftIconSet::Normal, "settings")
                    .size((20.0, 28.0))
                    .icon_size(20.0);
                ui.text(title.text("modal_title"))
                    .height(28.0)
                    .font_size(18.0);
            });
        })
        .content(move |ui| {
            let name = draft.name.clone();
            let field = body.clone();
            ui.form_field()
                .label(body.text("dialog_world_name"))
                .required(true)
                .content(move |ui| {
                    ui.text_field()
                        .placeholder(field.text("dialog_world_name"))
                        .bind_text(&name);
                });
            ui.switch()
                .text(body.text("dialog_particles"))
                .bind_checked(&draft.particles);
            ui.text(crate::locales::level(
                &body.locale,
                "dialog_render_distance",
                &draft.distance,
            ))
            .font_size(14.0);
            ui.slider().segments(4).bind_value(&draft.distance);
        })
        .actions(move |dialog, ui| {
            let settings = settings.clone();
            let cancel = dialog.clone();
            ui.button(actions.text("cancel"))
                .height(44.0)
                .on_activate(move |_| cancel.close());
            ui.button(actions.text("appbar_save"))
                .height(44.0)
                .variant(MinecraftButtonVariant::Primary)
                .disabled(Binding::derive({
                    let name = settings.name.clone();
                    move || name.get().trim().is_empty()
                }))
                .on_activate(move |_| {
                    settings.save();
                    dialog.close();
                });
        });
}

/** 用四个信号构造可调节的音量设置行。 */
pub(super) fn audio_rows(ui: &mut Ui, preview: &Preview, levels: &[Signal<u8>; 4]) {
    audio_fields(ui, &preview.locale, levels);
}

/** 在同一对话框内切换多个设置页面。 */
fn multipage_dialog(ui: &mut Ui, preview: &Preview) {
    let body = Preview {
        /* 对话框页独立于其他示例的禁用开关。 */
        locked: Signal::new(false),
        ..preview.clone()
    };
    let done = preview.text("appbar_done");
    ui.dialog()
        .bind_open(&preview.feedback.multipage.open)
        .title(preview.text("settings_title"))
        .surface_size(640.0, 460.0)
        .border_collapse(BorderCollapse::Auto)
        .scroll_mode(MinecraftDialogScrollMode::Disabled)
        .content_padding(0.0)
        .action_height(60.0)
        .actions_padding(8.0)
        .footer_bevel(true)
        .content(move |ui| multipage_body(ui, &body))
        .actions(move |dialog, ui| {
            ui.button(done.clone())
                .variant(MinecraftButtonVariant::Primary)
                .on_activate(move |_| dialog.close());
        });
}

/** 挂载普通对话框示例。 */
fn dialog(ui: &mut Ui, preview: &Preview) {
    let done = preview.text("appbar_done");
    ui.dialog()
        .bind_open(&preview.feedback.dialog)
        .title(preview.text("modal_title"))
        .text(preview.text("modal_text"))
        .surface_size(380.0, 210.0)
        .action_height(62.0)
        .actions_padding(8.0)
        .actions(move |dialog, ui| {
            ui.button(done.clone())
                .height(44.0)
                .on_activate(move |_| dialog.close());
        });
}

/** 展示抽屉的开合与停靠行为。 */
fn drawer(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.drawer()
        .bind_open(&preview.feedback.drawer)
        .drawer_size(260.0)
        .location(MinecraftOverlayLocation::End)
        .title(preview.text("show_drawer"))
        .content(move |ui| {
            ui.text(content.text("banner"));
        });
}

/** 挂载覆盖当前内容区的浮层。 */
fn overlay(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.overlay()
        .bind_open(&preview.feedback.overlay)
        .surface_size(285.0, 132.0)
        .content(move |ui| {
            let close = content.feedback.overlay.clone();
            ui.panel().title(content.text("show_overlay")).footer({
                let label = content.text("close");
                move |ui| {
                    let close = close.clone();
                    ui.button(label.clone()).on_activate(move |_| {
                        close.set(false);
                    });
                }
            });
        });
}
