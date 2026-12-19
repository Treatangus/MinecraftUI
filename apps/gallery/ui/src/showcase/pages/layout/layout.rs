//! 桌面和移动端共用的设置页，停靠区与主内容分别滚动。

use minecraftui::{
    Binding, CrossAxisAlignment, Length, MinecraftAppbar, MinecraftIconSet, MinecraftListItem,
    MinecraftScrollbarPlacement, MinecraftSidebarGroup, Signal, Ui,
};

use super::example_support::{demo_heading, demo_height, demo_width};
use super::settings::volume_row;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLayout",
    group: Group::Layout,
    icon: "grid",
    supports_disabling: false,
    render: layout,
    properties: &[
        "appbar",
        "viewport_height",
        "top_height",
        "bottom_height",
        "start_width",
        "end_width",
        "top",
        "bottom",
        "start",
        "end",
        "content",
        "bind_scroll_offset",
        "scrollbar_placement",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_layout("screen")
    .size((Length::Fill, Length::Fill))
    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
    .appbar("top", MinecraftAppbar::new().title("Settings"))
    .start(|ui| {
        ui.minecraft_sidebar("nav")
            .width(Length::Auto)
            .max_width(220.0)
            .items(vec![MinecraftListItem::new("audio", "Audio")]);
    })
    .bottom(|ui| { ui.minecraft_text("status").text("Ready"); })
    .content(|ui| { ui.minecraft_text("body").text("Volume"); });
"#,
};

const SECTIONS: [(&str, &str, MinecraftIconSet); 5] = [
    ("settings_general", "settings", MinecraftIconSet::Normal),
    ("settings_audio", "sound-block", MinecraftIconSet::Color),
    ("settings_account", "account", MinecraftIconSet::Color),
    (
        "settings_resources",
        "resource-packs",
        MinecraftIconSet::Color,
    ),
    ("settings_storage", "storage", MinecraftIconSet::Color),
];

const CHANNELS: [(&str, &str, u8); 4] = [
    ("settings_master", "settings_master_desc", 50),
    ("settings_music", "settings_music_desc", 30),
    ("settings_effects", "settings_effects_desc", 100),
    ("settings_ambient", "settings_ambient_desc", 100),
];

fn layout(ui: &mut Ui, preview: &Preview) {
    demo_heading(ui, preview, "layout_docked_demo");
    audio_layout(ui, preview);
    demo_heading(ui, preview, "layout_basic_demo");
    let content = preview.clone();
    let title = preview.text("layout_region_title");
    let status = preview.text("layout_region_status");
    let sample = ui
        .minecraft_layout("bands")
        .height(demo_height(preview) + 80.0)
        .top(move |ui| band(ui, title.clone()))
        .bottom(move |ui| band(ui, status.clone()))
        .content(move |ui| {
            for (index, key) in super::super::navigation::list::BIOMES.iter().enumerate() {
                ui.minecraft_setting_item(index.to_string())
                    .title(content.text(key))
                    .description(content.text("layout_region_details"));
            }
        });
    if demo_width(preview) >= 480.0 {
        let left = preview.text("navigation");
        let right = preview.text("layout_region_status");
        sample
            .start_width(114.0)
            .end_width(114.0)
            .start(move |ui| band(ui, left.clone()))
            .end(move |ui| band(ui, right.clone()));
    }
}

fn band(ui: &mut Ui, text: Binding<String>) {
    ui.minecraft_app("band")
        .background(0xff313233)
        .padding(10.0)
        .content(move |ui| {
            ui.minecraft_text("label")
                .font_size(14.0)
                .text(text.clone())
                .wrap(true);
        });
}

fn audio_layout(ui: &mut Ui, preview: &Preview) {
    let width = demo_width(preview);
    let compact = width < 460.0;
    let selected = Signal::new("settings_audio".to_owned());
    let offset = Signal::new(0.0);
    let values = CHANNELS.map(|(_, _, default)| Signal::new(default));
    let body = preview.clone();
    let page = selected.clone();
    let screen = ui
        .minecraft_layout("settings")
        .height(demo_height(preview) + 100.0)
        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
        .appbar(
            "bar",
            MinecraftAppbar::new()
                .title(preview.text("settings_title"))
                .height(46.0),
        )
        .bind_scroll_offset(offset.clone())
        .content(move |ui| {
            let (page, body, values) = (page.clone(), body.clone(), values.clone());
            ui.scope("current", move |ui| {
                let key = page.get();
                if key == "settings_audio" {
                    let (section, levels) = (body.clone(), values.clone());
                    ui.minecraft_section("audio")
                        .title(body.text("settings_audio"))
                        .description(body.text("settings_audio_description"))
                        .content(move |ui| {
                            for ((title, hint, _), level) in CHANNELS.iter().zip(&levels) {
                                volume_row(ui, &section, title, hint, level.clone());
                            }
                        });
                } else if let Some(&(id, icon, set)) = SECTIONS.iter().find(|entry| entry.0 == key)
                {
                    let label = body.text(id);
                    ui.row("selection")
                        .padding(12.0)
                        .gap(12.0)
                        .align(CrossAxisAlignment::Center)
                        .content(|ui| {
                            ui.minecraft_icon("icon", set, icon).size((28.0, 28.0));
                            ui.minecraft_text("label").text(label).wrap(true);
                        });
                }
            });
        });
    if width >= 260.0 {
        let side = preview.clone();
        screen.start(move |ui| {
            let items = SECTIONS
                .iter()
                .map(|&(id, name, set)| MinecraftListItem::new(id, side.text(id)).icon(set, name))
                .collect();
            let reset = offset.clone();
            ui.minecraft_sidebar("navigation")
                .width(Length::Auto)
                .max_width(220.0)
                .groups(vec![MinecraftSidebarGroup::new(
                    "settings",
                    side.text("settings_general"),
                    items,
                )])
                .compact(compact)
                .compact_labels(true)
                .icon_selection_trail(true)
                .bind_selection(selected.clone())
                .on_change(move |_| {
                    reset.set(0.0);
                });
        });
    }
}
