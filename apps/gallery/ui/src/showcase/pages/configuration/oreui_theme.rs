/*! 在当前作用域切换主题配色的示例。 */

use minecraftui::{
    Binding, MinecraftButtonVariant, MinecraftIconSet, MinecraftListItem,
    MinecraftListSelectionStyle, MinecraftThemeColors, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 主题页的配色覆盖属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "OreUiTheme",
    group: Group::Configuration,
    icon: "brush",
    supports_disabling: false,
    render: oreui_theme,
    properties: &["name", "colors", "content"],
    events: &[],
    example: sample!(configuration::ore_ui_theme),
};

/** 在局部界面范围应用自定义主题。 */
fn oreui_theme(ui: &mut Ui, preview: &Preview) {
    let custom = ui.state(false);
    let selected = ui.state("settings_music".to_owned());
    let volume = ui.state(60_u8);
    ui.switch()
        .text(preview.text("theme_custom"))
        .bind_checked(&custom);
    let preview = preview.clone();
    ui.oreui_theme()
        .name("ore-preview")
        .colors(Binding::derive(move || {
            if custom.get() {
                MinecraftThemeColors {
                    background: Some(0xff242237),
                    surface: Some(0xff343152),
                    text: Some(0xffe6d1fc),
                    text_secondary: Some(0xffd8bafd),
                    surface_selected: Some(0xff64488a),
                    track: Some(0xff635d7e),
                    track_fill: Some(0xff9563cd),
                    thumb: Some(0xfff3dffd),
                    border: Some(0xff211838),
                    primary: Some(0xff774cb1),
                    primary_hover: Some(0xff69439e),
                    primary_active: Some(0xff54337e),
                    ..MinecraftThemeColors::default()
                }
            } else {
                MinecraftThemeColors::default()
            }
        }))
        .content(move |ui| {
            ui.app().padding(8.0).content({
                let preview = preview.clone();
                let selected = selected.clone();
                let volume = volume.clone();
                move |ui| {
                    ui.panel()
                        .title(preview.text("state_inherited"))
                        .gap(6.0)
                        .content({
                            let preview = preview.clone();
                            let selected = selected.clone();
                            let volume = volume.clone();
                            move |ui| {
                                ui.text(preview.text("welcome_overworld"));
                                ui.button(preview.text("confirm"))
                                    .variant(MinecraftButtonVariant::Primary);
                                ui.list()
                                    .bind_selection(&selected)
                                    .show_indicator(false)
                                    .selection_style(MinecraftListSelectionStyle::Fill)
                                    .items(vec![
                                        MinecraftListItem::new(
                                            "settings_music",
                                            preview.text("settings_music"),
                                        )
                                        .icon(MinecraftIconSet::Normal, "world"),
                                        MinecraftListItem::new(
                                            "settings_effects",
                                            preview.text("settings_effects"),
                                        )
                                        .icon(MinecraftIconSet::Normal, "star"),
                                    ]);
                                let state = preview.clone();
                                let selected = selected.clone();
                                let volume = volume.clone();
                                ui.view(move |ui| {
                                    let (title, description) = if selected.get() == "settings_music"
                                    {
                                        ("settings_music", "settings_music_desc")
                                    } else {
                                        ("settings_effects", "settings_effects_desc")
                                    };
                                    crate::showcase::pages::layout::settings::volume_row(
                                        ui,
                                        &state,
                                        title,
                                        description,
                                        volume.clone(),
                                    );
                                });
                            }
                        });
                }
            });
        });
}
