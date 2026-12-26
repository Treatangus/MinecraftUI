/*! 自定义对话框只声明一次完整布局。标题、表单和操作按钮都是普通控件。 */
use crate::{
    locales::label,
    views::audio::{AUDIO_DEFAULTS, audio_fields},
};
use minecraftui::{
    Locale, MinecraftButtonVariant, MinecraftDialogActions, MinecraftDialogCloseReason, Signal, Ui,
};

/** 每次打开都从已保存的音量创建草稿。取消、返回或外部关闭均不会提交。 */
pub fn audio_dialog(
    ui: &mut Ui,
    open: &Signal<bool>,
    locale: &Signal<Locale>,
    saved: &Signal<[u8; 4]>,
) {
    let locale = locale.clone();
    let saved = saved.clone();
    ui.dialog()
        .bind_open(open)
        .width(460.)
        .close_on_overlay(false)
        .show(move |ui| {
            let draft = ui.remember(|| saved.peek().map(Signal::new));
            let dialog = ui.require::<MinecraftDialogActions>();

            ui.column().gap(10.).content(|ui| {
                ui.row().gap(8.).content(|ui| {
                    ui.icon("mc-settings").size((24., 24.));
                    ui.text(label(&locale, "settings_audio"))
                        .font_size(20.)
                        .wrap(true);
                });
                ui.divider();
                audio_fields(ui, &locale, &draft);
                ui.row().gap(8.).wrap(true).content(|ui| {
                    let levels = draft.clone();
                    ui.button(label(&locale, "combo_reset_short"))
                        .min_width(82.)
                        .on_activate(move |_| {
                            for (level, initial) in levels.iter().zip(AUDIO_DEFAULTS) {
                                level.set(initial);
                            }
                        });
                    let cancel = dialog.clone();
                    ui.button(label(&locale, "cancel"))
                        .min_width(88.)
                        .on_activate(move |_| {
                            cancel.try_close(MinecraftDialogCloseReason::Cancel);
                        });
                    let target = saved.clone();
                    ui.button(label(&locale, "appbar_done"))
                        .min_width(88.)
                        .variant(MinecraftButtonVariant::Primary)
                        .on_activate(move |_| {
                            if dialog.try_close(MinecraftDialogCloseReason::Confirm) {
                                target.set(draft.each_ref().map(Signal::peek));
                            }
                        });
                });
            });
        });
}
