//! 在当前作用域切换主题配色的示例。

use minecraftui::{
    Binding, MinecraftButtonStyle, MinecraftIconSet, MinecraftListItem,
    MinecraftListSelectionStyle, MinecraftThemeColors, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "OreUiTheme",
    group: Group::Configuration,
    icon: "brush",
    supports_disabling: false,
    render: oreui_theme,
    properties: &["name", "colors", "content", "MinecraftThemeColors"],
    events: &[],
    dsl: r#"
ui.oreui_theme("theme")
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
    .content(|ui| { ui.minecraft_text("title").text("Forest"); });
"#,
};

fn oreui_theme(ui: &mut Ui, preview: &Preview) {
    let custom = Signal::new(false);
    let selected = Signal::new("settings_music".to_owned());
    let volume = Signal::new(60_u8);
    ui.minecraft_switch("alternate_theme")
        .text(preview.text("theme_custom"))
        .bind_checked(custom.clone());
    let preview = preview.clone();
    ui.oreui_theme("theme")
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
            ui.minecraft_app("surface").padding(8.0).content({
                let preview = preview.clone();
                let selected = selected.clone();
                let volume = volume.clone();
                move |ui| {
                    ui.minecraft_panel("scope")
                        .title(preview.text("state_inherited"))
                        .gap(6.0)
                        .content({
                            let preview = preview.clone();
                            let selected = selected.clone();
                            let volume = volume.clone();
                            move |ui| {
                                ui.minecraft_text("themed")
                                    .text(preview.text("welcome_overworld"));
                                ui.minecraft_button("primary")
                                    .text(preview.text("confirm"))
                                    .style(MinecraftButtonStyle::Green);
                                ui.minecraft_list("channels")
                                    .bind_single(selected.clone())
                                    .show_radio(false)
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
                                ui.scope("channel_settings", move |ui| {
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
