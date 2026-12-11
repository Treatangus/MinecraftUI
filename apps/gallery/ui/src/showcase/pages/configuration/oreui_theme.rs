//! 在当前作用域切换主题配色的示例。

use minecraftui::{Binding, MinecraftButtonStyle, MinecraftThemeColors, Signal, Ui};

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
        ..MinecraftThemeColors::default()
    })
    .content(|ui| { ui.minecraft_text("title").text("Forest"); });
"#,
};

fn oreui_theme(ui: &mut Ui, preview: &Preview) {
    let custom = Signal::new(false);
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
                move |ui| {
                    ui.minecraft_panel("scope")
                        .title(preview.text("state_inherited"))
                        .gap(6.0)
                        .content({
                            let preview = preview.clone();
                            move |ui| {
                                ui.minecraft_text("themed")
                                    .text(preview.text("welcome_overworld"));
                                ui.minecraft_button("primary")
                                    .text(preview.text("confirm"))
                                    .style(MinecraftButtonStyle::Green);
                                ui.minecraft_named_icon("star", "mc-star");
                            }
                        });
                }
            });
        });
}
