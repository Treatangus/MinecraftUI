/*! 桌面和移动端共用的设置页，停靠区与主内容分别滚动。 */

use minecraftui::{
    Binding, CrossAxisAlignment, Length, MinecraftAppBar, MinecraftIconSet, MinecraftListItem,
    MinecraftScrollbarPlacement, MinecraftSidebarGroup, Ui,
};

use super::example_support::{demo_heading, demo_height, demo_width};
use super::settings::volume_row;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 应用布局页的停靠与主体配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLayout",
    group: Group::Layout,
    icon: "grid",
    supports_disabling: false,
    render: layout,
    properties: &[
        "app_bar",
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
    example: sample!(layout::layout),
};

/** 示例设置页的导航标题和图标。 */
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

/** 音频设置中的通道名称与初始音量。 */
const CHANNELS: [(&str, &str, u8); 4] = [
    ("settings_master", "settings_master_desc", 50),
    ("settings_music", "settings_music_desc", 30),
    ("settings_effects", "settings_effects_desc", 100),
    ("settings_ambient", "settings_ambient_desc", 100),
];

/** 展示可适应窗口宽度的应用布局。 */
fn layout(ui: &mut Ui, preview: &Preview) {
    demo_heading(ui, preview, "layout_docked_demo");
    audio_layout(ui, preview);
    demo_heading(ui, preview, "layout_basic_demo");
    let content = preview.clone();
    let title = preview.text("layout_region_title");
    let status = preview.text("layout_region_status");
    let sample = ui
        .layout()
        .height(demo_height(preview) + 80.0)
        .top(move |ui| band(ui, title.clone()))
        .bottom(move |ui| band(ui, status.clone()))
        .content(move |ui| {
            for &key in super::super::navigation::list::BIOMES.iter() {
                ui.key(key, |ui| {
                    crate::settings::information(
                        ui,
                        content.text(key),
                        content.text("layout_region_details"),
                    );
                });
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

/** 构造应用布局的横向内容区。 */
fn band(ui: &mut Ui, text: Binding<String>) {
    ui.app()
        .background(0xff313233)
        .padding(10.0)
        .content(move |ui| {
            ui.text(text.clone()).font_size(14.0).wrap(true);
        });
}

/** 组合独立滚动的音频导航与设置正文。 */
fn audio_layout(ui: &mut Ui, preview: &Preview) {
    let width = demo_width(preview);
    let compact = width < 460.0;
    let selected = ui.state("settings_audio".to_owned());
    let offset = ui.state(0.0);
    let values = CHANNELS.map(|(_, _, default)| ui.state(default));
    let body = preview.clone();
    let page = selected.clone();
    let screen = ui
        .layout()
        .height(demo_height(preview) + 100.0)
        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
        .app_bar(
            MinecraftAppBar::new()
                .title(preview.text("settings_title"))
                .height(46.0),
        )
        .bind_scroll_offset(&offset)
        .content(move |ui| {
            let (page, body, values) = (page.clone(), body.clone(), values.clone());
            ui.view(move |ui| {
                let key = page.get();
                if key == "settings_audio" {
                    let (section, levels) = (body.clone(), values.clone());
                    ui.section()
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
                    ui.row()
                        .padding(12.0)
                        .gap(12.0)
                        .align(CrossAxisAlignment::Center)
                        .content(|ui| {
                            ui.icon_from_set(set, icon).size((28.0, 28.0));
                            ui.text(label).wrap(true);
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
            ui.sidebar()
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
                .bind_selection(&selected)
                .on_change(move |_| {
                    reset.set(0.0);
                });
        });
    }
}
