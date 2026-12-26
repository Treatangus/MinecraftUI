/*! 配置的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 语言配置的最小可运行示例。 */
pub fn locale_provider(ui: &mut Ui) {
    ui.locale_provider()
        .language("zh-hans")
        .fallback("en")
        .messages("en", [("worlds".into(), "Worlds".into())].into())
        .messages("zh-hans", [("worlds".into(), "世界".into())].into())
        .content(|ui| {
            ui.text(tr("worlds"));
        });
}

/** Ore UI 主题的最小可运行示例。 */
pub fn ore_ui_theme(ui: &mut Ui) {
    ui.oreui_theme()
        .name("world")
        .colors(MinecraftThemeColors {
            text: Some(0xffb7f3a3),
            text_secondary: Some(0xffaec4ac),
            surface_selected: Some(0xff295a3a),
            track: Some(0xff758e77),
            track_fill: Some(0xff338c50),
            thumb: Some(0xffdefeda),
            ..MinecraftThemeColors::default()
        })
        .content(|ui| {
            ui.text("Forest");
        });
}
