//! 分区和设置项共用的音量、开关示例。

use minecraftui::{Binding, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const SECTION: ComponentPage = ComponentPage {
    name: "MinecraftSection",
    group: Group::Layout,
    icon: "blocks",
    supports_disabling: false,
    render: section,
    properties: &["title", "description", "content", "gap"],
    events: &[],
    dsl: r#"
ui.minecraft_section("audio")
    .title("Audio")
    .description("Music and sound levels")
    .content(|ui| {
        ui.minecraft_setting_item("music")
            .title("Music")
            .content(|ui| { ui.minecraft_slider("level").frame(false); });
    });
"#,
};

pub(in crate::showcase) const ITEM: ComponentPage = ComponentPage {
    name: "MinecraftSettingItem",
    group: Group::Layout,
    icon: "settings",
    supports_disabling: false,
    render: setting_item,
    properties: &[
        "title",
        "description",
        "value",
        "content",
        "trailing",
        "divider",
    ],
    events: &[],
    dsl: r#"
let volume = Signal::new(50_u8);
let label = volume.clone();
ui.minecraft_setting_item("volume")
    .title("Music")
    .value(Binding::derive(move || format!("{}%", label.get())))
    .content(move |ui| {
        ui.minecraft_slider("level").frame(false).bind_value(volume.clone());
    });
ui.minecraft_setting_item("background")
    .title("Background music")
    .trailing(|ui| { ui.minecraft_switch("enabled").width(76.0).frame(false); });
"#,
};

fn section(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_section("playback")
        .title(preview.text("settings_audio"))
        .description(preview.text("settings_audio_description"))
        .content(move |ui| {
            volume_row(
                ui,
                &content,
                "settings_master",
                "settings_master_desc",
                Signal::new(50),
            );
            volume_row(
                ui,
                &content,
                "settings_music",
                "settings_music_desc",
                Signal::new(30),
            );
        });
}

fn setting_item(ui: &mut Ui, preview: &Preview) {
    volume_row(
        ui,
        preview,
        "settings_effects",
        "settings_effects_desc",
        Signal::new(100),
    );
    let enabled = Signal::new(true);
    ui.minecraft_setting_item("playback")
        .title(preview.text("settings_music"))
        .description(preview.text("settings_music_desc"))
        .divider(false)
        .trailing(move |ui| {
            ui.minecraft_switch("music")
                .width(76.0)
                .frame(false)
                .bind_checked(enabled.clone());
        });
}

pub(in crate::showcase) fn volume_row(
    ui: &mut Ui,
    preview: &Preview,
    title: &'static str,
    description: &'static str,
    volume: Signal<u8>,
) {
    let label = volume.clone();
    let disabled = preview.disabled();
    ui.minecraft_setting_item(title)
        .title(preview.text(title))
        .description(preview.text(description))
        .value(Binding::derive(move || format!("{}%", label.get())))
        .content(move |ui| {
            ui.minecraft_slider("level")
                .frame(false)
                .bind_value(volume.clone())
                .disabled(disabled.clone());
        });
}
