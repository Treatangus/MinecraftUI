/*! 对话框内部编辑草稿，页面只读取最终保存的结果。 */
use crate::{dialogs::audio::audio_dialog, views::audio::AUDIO_DEFAULTS};
use minecraftui::{Density, Locale, MinecraftButtonVariant, Ui};

/** 编辑草稿与已保存音量分别归弹窗和页面持有。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let locale = ui.remember_by(zh, || {
        minecraftui::Signal::new(if zh { Locale::ZhHans } else { Locale::En })
    });
    let open = ui.state(false);
    let saved = ui.state(AUDIO_DEFAULTS);
    let levels = saved.clone();
    let launch = open.clone();
    ui.column()
        .gap(if density == Density::Compact { 8. } else { 16. })
        .content(|ui| {
            ui.view(move |ui| {
                let titles = if zh {
                    ["总音量", "音乐", "音效", "环境"]
                } else {
                    ["Master", "Music", "Effects", "Ambient"]
                };
                ui.row().gap(8.).wrap(true).content(|ui| {
                    for (title, value) in titles.into_iter().zip(levels.get()) {
                        ui.column()
                            .width(minecraftui::Length::Percent(50.))
                            .gap(2.)
                            .content(|ui| {
                                ui.text(title)
                                    .font_size(14.)
                                    .color(minecraftui::ThemeColor::TextSecondary);
                                ui.text(format!("{value}%")).font_size(18.);
                            });
                    }
                });
            });
            ui.button(if zh { "编辑音量" } else { "Edit volume" })
                .icon("mc-x-sound-block")
                .variant(MinecraftButtonVariant::Primary)
                .test_tag("edit-audio")
                .on_activate(move |_| {
                    launch.set(true);
                });
        });
    audio_dialog(ui, &open, &locale, &saved);
}
