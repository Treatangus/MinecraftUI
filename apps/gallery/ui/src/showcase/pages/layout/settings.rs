/*! 分区和设置项共用的音量、开关示例。 */

use minecraftui::{Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 设置分区页的布局和内容属性。 */
pub(in crate::showcase) const SECTION: ComponentPage = ComponentPage {
    name: "MinecraftSection",
    group: Group::Layout,
    icon: "blocks",
    supports_disabling: false,
    render: section,
    properties: &[
        "leading_icon",
        "density",
        "divider",
        "frame",
        "header_content",
        "header_padding",
        "content_padding",
        "actions",
        "title",
        "description",
        "content",
        "gap",
    ],
    events: &[],
    example: sample!(layout::section),
};

/** 使用应用层组合函数展示设置，链接到真实源码。 */
pub(in crate::showcase) const ITEM: ComponentPage = ComponentPage {
    name: "SettingsExamples",
    group: Group::Layout,
    icon: "settings",
    supports_disabling: true,
    render: settings_examples,
    properties: &[],
    events: &[],
    example: crate::examples::Example::file(include_str!("../../../settings/mod.rs")),
};

/** 展示同一分区下的不同设置项。 */
fn section(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.section()
        .title(preview.text("settings_audio"))
        .description(preview.text("settings_audio_description"))
        .content(move |ui| {
            let master = ui.state(50);
            let music = ui.state(30);
            volume_row(
                ui,
                &content,
                "settings_master",
                "settings_master_desc",
                master,
            );
            volume_row(ui, &content, "settings_music", "settings_music_desc", music);
        });
}

/** 组合音量和开关设置示例。 */
fn settings_examples(ui: &mut Ui, preview: &Preview) {
    let volume = ui.state(100);
    let enabled = ui.state(true);
    volume_row(
        ui,
        preview,
        "settings_effects",
        "settings_effects_desc",
        volume,
    );
    crate::settings::switch_item(
        ui,
        preview.text("settings_music"),
        Some(preview.text("settings_music_desc")),
        &enabled,
        preview.disabled(),
        |_| {},
    );
}

/** 构造可调整音量的设置行。 */
pub(in crate::showcase) fn volume_row(
    ui: &mut Ui,
    preview: &Preview,
    title: &'static str,
    description: &'static str,
    volume: Signal<u8>,
) {
    crate::settings::volume_item(
        ui,
        preview.text(title),
        Some(preview.text(description)),
        &volume,
        preview.disabled(),
    );
}
