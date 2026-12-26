/*! 音量表单只编辑调用者传入的状态，页面和弹窗共用。 */
use crate::{locales::label, settings::volume_item};
use minecraftui::{Locale, Signal, Ui};

/** 示例的四路初始音量，依次为总音量、音乐、音效和环境音。 */
pub const AUDIO_DEFAULTS: [u8; 4] = [50, 30, 100, 100];

/** 按音量数组的顺序保存通道标题和说明的翻译键。 */
const CHANNELS: [(&str, &str); 4] = [
    ("settings_master", "settings_master_desc"),
    ("settings_music", "settings_music_desc"),
    ("settings_effects", "settings_effects_desc"),
    ("settings_ambient", "settings_ambient_desc"),
];

/** 在多页设置和临时编辑器中使用同一个表单。每个频道独立响应。 */
pub fn audio_fields(ui: &mut Ui, locale: &Signal<Locale>, levels: &[Signal<u8>; 4]) {
    /* 横屏手机优先让四个频道和底部操作同时可见。窄屏或大字号改回包含说明的单列。 */
    let compact =
        ui.viewport().height < ui.font_size(570.) && ui.available_width() >= ui.font_size(396.);
    let fields = |ui: &mut Ui| {
        for ((title, description), level) in CHANNELS.iter().copied().zip(levels) {
            ui.key(title, |ui| {
                if compact {
                    ui.column().width_percent(50.).content(|ui| {
                        volume_item(ui, label(locale, title), None, level, false);
                    });
                } else {
                    volume_item(
                        ui,
                        label(locale, title),
                        Some(label(locale, description)),
                        level,
                        false,
                    );
                }
            });
        }
    };
    if compact {
        ui.row().wrap(true).gap(8.).content(fields);
    } else {
        fields(ui);
    }
}
