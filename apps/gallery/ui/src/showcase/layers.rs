//! 由 Gallery 根节点承载的演示覆盖层和共用状态。

use minecraftui::{
    Binding, BorderCollapse, MinecraftButtonStyle, MinecraftDialogScrollMode, MinecraftIconSet,
    MinecraftOverlayLocation, Signal, Ui,
};

use super::pages::layout::settings::volume_row;
use super::pages::overlays::dialog::{MultiPageSettings, multipage_body};
use super::{Preview, shell::responsive};

const AUDIO_DEFAULTS: [u8; 4] = [50, 30, 100, 100];
const AUDIO_CHANNELS: [(&str, &str); 4] = [
    ("settings_master", "settings_master_desc"),
    ("settings_music", "settings_music_desc"),
    ("settings_effects", "settings_effects_desc"),
    ("settings_ambient", "settings_ambient_desc"),
];

#[derive(Clone)]
pub(super) struct Feedback {
    pub overlay: Signal<bool>,
    pub drawer: Signal<bool>,
    pub dialog: Signal<bool>,
    pub audio_dialog: Signal<bool>,
    audio_levels: [Signal<u8>; 4],
    pub multipage: MultiPageSettings,
    pub persistent_dialog: Signal<bool>,
    pub(super) dialog_settings: DialogSettings,
    pub(super) dialog_confirmation: Signal<bool>,
    pub(super) dialog_confirmation_stacked: Signal<bool>,
    pub(super) dialog_confirmation_accepted: Signal<bool>,
    pub confirm: Signal<bool>,
    pub confirm_adaptive: Signal<bool>,
    pub mask: Signal<bool>,
    pub confirmed: Signal<bool>,
}

impl Feedback {
    pub fn new() -> Self {
        Self {
            overlay: Signal::new(false),
            drawer: Signal::new(false),
            dialog: Signal::new(false),
            audio_dialog: Signal::new(false),
            audio_levels: AUDIO_DEFAULTS.map(Signal::new),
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

#[derive(Clone)]
pub(super) struct DialogSettings {
    name: Signal<String>,
    particles: Signal<bool>,
    distance: Signal<u8>,
    pub(super) saved: Signal<Option<(String, bool, u8)>>,
}

impl DialogSettings {
    fn new() -> Self {
        Self {
            name: Signal::new(String::from("Overworld")),
            particles: Signal::new(true),
            distance: Signal::new(50),
            saved: Signal::new(None),
        }
    }

    pub(super) fn restore(&self) {
        // 每次打开从已保存的配置开始，取消的输入不会带到下一次。
        let (name, particles, distance) = self
            .saved
            .peek()
            .unwrap_or_else(|| (String::from("Overworld"), true, 50));
        self.name.set(name);
        self.particles.set(particles);
        self.distance.set(distance);
    }

    fn save(&self) {
        self.saved.set(Some((
            self.name.peek(),
            self.particles.peek(),
            self.distance.peek(),
        )));
    }
}

pub(super) fn open_demo(ui: &mut Ui, preview: &Preview, label: &'static str, state: &Signal<bool>) {
    let open = state.clone();
    ui.minecraft_button(label)
        .text(preview.text(label))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            open.set(true);
        });
}

pub(super) fn layers(ui: &mut Ui, preview: &Preview) {
    let base = preview.clone();
    ui.minecraft_loading_mask(
        "loading_mask",
        preview.feedback.mask.clone(),
        preview.viewport(),
    )
    .text(preview.text("loading"))
    .base(move |ui| confirm(ui, &base));
}

fn confirm(ui: &mut Ui, preview: &Preview) {
    let (base, content) = (preview.clone(), preview.clone());
    let confirmed = preview.feedback.confirmed.clone();
    let adaptive = preview.feedback.confirm_adaptive.get();
    ui.minecraft_confirm(
        "confirm",
        preview.feedback.confirm.clone(),
        preview.viewport(),
    )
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
    .show_close(adaptive)
    .on_confirm(move || {
        confirmed.set(true);
    })
    .base(move |ui| confirmation_dialog(ui, &base))
    .content(move |ui| {
        ui.minecraft_text("message")
            .text(content.text("confirm_body"))
            .wrap(true);
    });
}

fn confirmation_dialog(ui: &mut Ui, preview: &Preview) {
    let base = preview.clone();
    let accepted = preview.feedback.dialog_confirmation_accepted.clone();
    let stacked = preview.feedback.dialog_confirmation_stacked.get();
    let (height, footer_height) = if stacked {
        (250.0, 120.0)
    } else {
        (198.0, 68.0)
    };
    let close_label = preview.text("close");
    let confirm_label = preview.text("confirm");
    ui.minecraft_dialog(
        "confirmation_dialog",
        preview.feedback.dialog_confirmation.clone(),
        preview.viewport(),
    )
    .title(preview.text("dialog_confirm_title"))
    .text(preview.text("confirm_body"))
    .show_close(false)
    .persistent(true)
    .surface_size(352.0, height)
    .action_height(footer_height)
    .stack_actions(stacked)
    .action_padding(12.0.into())
    .footer_bevel(true)
    .base(move |ui| persistent_dialog(ui, &base))
    .actions(move |dialog, ui| {
        let accepted = accepted.clone();
        let close = dialog.clone();
        ui.minecraft_button("close")
            .height(44.0)
            .text(close_label.clone())
            .on_activate(move |_| close.close());
        ui.minecraft_button("confirm")
            .height(44.0)
            .text(confirm_label.clone())
            .style(MinecraftButtonStyle::Green)
            .on_activate(move |_| {
                accepted.set(true);
                dialog.close();
            });
    });
}

fn persistent_dialog(ui: &mut Ui, preview: &Preview) {
    let base = preview.clone();
    let (title, body, actions) = (preview.clone(), preview.clone(), preview.clone());
    let settings = preview.feedback.dialog_settings.clone();
    let draft = settings.clone();
    ui.minecraft_dialog(
        "persistent_dialog",
        preview.feedback.persistent_dialog.clone(),
        preview.viewport(),
    )
    .persistent(true)
    .show_close(false)
    .surface_size(420.0, 420.0)
    .body_padding(12.0.into())
    .body_gap(10.0)
    .action_height(62.0)
    .action_padding(8.0.into())
    .base(move |ui| audio_dialog(ui, &base))
    .title_content(move |ui| {
        ui.row("settings_title").gap(8.0).content(|ui| {
            ui.minecraft_icon("icon", MinecraftIconSet::Normal, "settings")
                .size((20.0, 28.0))
                .icon_size(20.0);
            ui.minecraft_text("caption")
                .height(28.0)
                .text(title.text("modal_title"))
                .font_size(18.0);
        });
    })
    .content(move |ui| {
        let name = draft.name.clone();
        let field = body.clone();
        ui.minecraft_form_field("name")
            .label(body.text("dialog_world_name"))
            .required(true)
            .content(move |ui| {
                ui.minecraft_text_field("input")
                    .placeholder(field.text("dialog_world_name"))
                    .bind_text(name.clone());
            });
        ui.minecraft_switch("world_particles")
            .text(body.text("dialog_particles"))
            .bind_checked(draft.particles.clone());
        ui.minecraft_text("simulation_value")
            .text(crate::locales::level(
                &body.locale,
                "dialog_render_distance",
                &draft.distance,
            ))
            .font_size(14.0);
        ui.minecraft_slider("render_distance")
            .segments(4)
            .bind_value(draft.distance.clone());
    })
    .actions(move |dialog, ui| {
        let settings = settings.clone();
        let cancel = dialog.clone();
        ui.minecraft_button("cancel")
            .height(44.0)
            .text(actions.text("cancel"))
            .on_activate(move |_| cancel.close());
        ui.minecraft_button("save")
            .height(44.0)
            .text(actions.text("appbar_save"))
            .style(MinecraftButtonStyle::Green)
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

fn audio_dialog(ui: &mut Ui, preview: &Preview) {
    let (base, body) = (preview.clone(), preview.clone());
    let reset = preview.text("reset_preview");
    let done = preview.text("appbar_done");
    let levels = preview.feedback.audio_levels.clone();
    ui.minecraft_dialog(
        "audio_dialog",
        preview.feedback.audio_dialog.clone(),
        preview.viewport(),
    )
    .title(preview.text("settings_audio_description"))
    .surface_size(416.0, 364.0)
    .body_padding(0.0.into())
    .body_gap(0.0)
    .action_padding(12.0.into())
    .footer_bevel(true)
    .base(move |ui| multipage_dialog(ui, &base))
    .content(move |ui| {
        audio_rows(ui, &body, &body.feedback.audio_levels);
    })
    .actions(move |dialog, ui| {
        let levels = levels.clone();
        ui.minecraft_button("reset")
            .text(reset.clone())
            .on_activate(move |_| {
                for (level, initial) in levels.iter().zip(AUDIO_DEFAULTS) {
                    level.set(initial);
                }
            });
        ui.minecraft_button("done")
            .text(done.clone())
            .style(MinecraftButtonStyle::Green)
            .on_activate(move |_| dialog.close());
    });
}

pub(super) fn audio_rows(ui: &mut Ui, preview: &Preview, levels: &[Signal<u8>; 4]) {
    for ((title, description), level) in AUDIO_CHANNELS.into_iter().zip(levels) {
        volume_row(ui, preview, title, description, level.clone());
    }
}

fn multipage_dialog(ui: &mut Ui, preview: &Preview) {
    let base = preview.clone();
    let body = Preview {
        // 对话框页独立于其他示例的禁用开关。
        locked: Signal::new(false),
        ..preview.clone()
    };
    let done = preview.text("appbar_done");
    ui.minecraft_dialog(
        "multipage_dialog",
        preview.feedback.multipage.open.clone(),
        preview.viewport(),
    )
    .title(preview.text("settings_title"))
    .surface_size(640.0, 460.0)
    .border_collapse(BorderCollapse::Auto)
    .scroll_mode(MinecraftDialogScrollMode::Disabled)
    .body_padding(0.0.into())
    .action_height(60.0)
    .action_padding(8.0.into())
    .footer_bevel(true)
    .base(move |ui| dialog(ui, &base))
    .content(move |ui| multipage_body(ui, &body))
    .actions(move |dialog, ui| {
        ui.minecraft_button("done")
            .text(done.clone())
            .style(MinecraftButtonStyle::Green)
            .on_activate(move |_| dialog.close());
    });
}

fn dialog(ui: &mut Ui, preview: &Preview) {
    let base = preview.clone();
    let done = preview.text("appbar_done");
    ui.minecraft_dialog(
        "dialog",
        preview.feedback.dialog.clone(),
        preview.viewport(),
    )
    .title(preview.text("modal_title"))
    .text(preview.text("modal_text"))
    .surface_size(380.0, 210.0)
    .action_height(62.0)
    .action_padding(8.0.into())
    .actions(move |dialog, ui| {
        ui.minecraft_button("done")
            .height(44.0)
            .text(done.clone())
            .on_activate(move |_| dialog.close());
    })
    .base(move |ui| drawer(ui, &base));
}

fn drawer(ui: &mut Ui, preview: &Preview) {
    let (base, content) = (preview.clone(), preview.clone());
    ui.minecraft_drawer(
        "demo_drawer",
        preview.feedback.drawer.clone(),
        preview.viewport(),
    )
    .drawer_size(260.0)
    .location(MinecraftOverlayLocation::End)
    .title(preview.text("show_drawer"))
    .base(move |ui| overlay(ui, &base))
    .content(move |ui| {
        ui.minecraft_text("body").text(content.text("banner"));
    });
}

fn overlay(ui: &mut Ui, preview: &Preview) {
    let (base, content) = (preview.clone(), preview.clone());
    ui.minecraft_overlay(
        "overlay",
        preview.feedback.overlay.clone(),
        preview.viewport(),
    )
    .surface_size(285.0, 132.0)
    .base(move |ui| responsive(ui, &base))
    .content(move |ui| {
        let close = content.feedback.overlay.clone();
        ui.minecraft_panel("surface")
            .title(content.text("show_overlay"))
            .footer({
                let label = content.text("close");
                move |ui| {
                    let close = close.clone();
                    ui.minecraft_button("close")
                        .text(label.clone())
                        .on_activate(move |_| {
                            close.set(false);
                        });
                }
            });
    });
}
