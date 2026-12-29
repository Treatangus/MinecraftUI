/*! 列表的选择模式、展开行和内容区域。 */

use minecraftui::{
    Binding, MinecraftIconSet, MinecraftListDivider, MinecraftListItem,
    MinecraftListSelectionStyle, MinecraftListStyle, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 列表示例使用的生物群系名称。 */
pub(in crate::showcase::pages) const BIOMES: [&str; 8] = [
    "scroll_one",
    "scroll_two",
    "scroll_three",
    "scroll_four",
    "scroll_five",
    "scroll_six",
    "scroll_seven",
    "scroll_eight",
];

/** 列表页的选择和内容属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftList",
    group: Group::Navigation,
    icon: "list",
    supports_disabling: true,
    render: list,
    properties: &[
        "density",
        "item_height",
        "item_padding",
        "item_gap",
        "indicator_position",
        "selection",
        "default_selection",
        "items",
        "mode",
        "icon_size",
        "style",
        "divider",
        "disabled",
        "compact",
        "selection_style",
        "show_indicator",
        "bind_selection",
    ],
    events: &[
        "on_activate(FnMut(MinecraftListEvent))",
        "on_change(FnMut(MinecraftListEvent))",
    ],
    example: sample!(navigation::list),
};

/** 展示列表选择、展开行和自定义内容区域。 */
fn list(ui: &mut Ui, preview: &Preview) {
    list_heading(ui, preview, "list_settings");
    let enabled = ui.state(true);
    let locked = preview.disabled();
    let biome = ui.state(BIOMES[0].to_owned());
    let value = biome.clone();
    let names = BIOMES[..3]
        .iter()
        .map(|&key| (key, preview.text(key)))
        .collect::<Vec<_>>();
    let choices = names.clone();
    ui.list()
        .divider(MinecraftListDivider::Full)
        .disabled(preview.disabled())
        .items(vec![
            MinecraftListItem::new("music", preview.text("settings_music"))
                .icon(MinecraftIconSet::Color, "sound-block")
                .description(preview.text("settings_music_desc"))
                .trailing_content(76.0, move |ui| {
                    ui.switch()
                        .frame(false)
                        .bind_checked(&enabled)
                        .disabled(locked.clone());
                }),
            MinecraftListItem::new("biome", preview.text("list_biome"))
                .icon(MinecraftIconSet::Color, "server")
                .description(Binding::derive(move || {
                    let key = value.get();
                    names
                        .iter()
                        .find(|(id, _)| *id == key)
                        .map_or_else(String::new, |(_, name)| name.get())
                }))
                .default_expanded(true)
                .expanded_content(move |ui| {
                    ui.list()
                        .items(
                            choices
                                .iter()
                                .map(|(key, name)| MinecraftListItem::new(*key, name.clone()))
                                .collect(),
                        )
                        .bind_selection(&biome);
                }),
            MinecraftListItem::new("storage", preview.text("settings_storage"))
                .icon(MinecraftIconSet::Color, "storage")
                .icon_right(MinecraftIconSet::Normal, "chevron-right"),
        ]);
    slider_rows(ui, preview);
    list_heading(ui, preview, "list_resources");
    let resources = [
        ("settings_account", "account"),
        ("settings_resources", "resource-packs"),
        ("sidebar_servers", "server"),
    ];
    ui.list()
        .icon_size(28.0)
        .divider(MinecraftListDivider::Full)
        .disabled(preview.disabled())
        .items(
            resources
                .into_iter()
                .map(|(name, icon)| {
                    MinecraftListItem::new(name, preview.text(name))
                        .icon(MinecraftIconSet::Color, icon)
                        .description(preview.text("state_success"))
                        .icon_right(MinecraftIconSet::Normal, "chevron-right")
                })
                .collect(),
        );
    let items = || {
        BIOMES[..3]
            .iter()
            .map(|&key| MinecraftListItem::new(key, preview.text(key)).disabled(key == BIOMES[2]))
            .collect()
    };
    list_heading(ui, preview, "list_action");
    let last_action = ui.state("list_no_action");
    ui.list()
        .style(MinecraftListStyle::Raised)
        .items(vec![
            MinecraftListItem::new("list_open", preview.text("list_open"))
                .icon(MinecraftIconSet::Normal, "world"),
            MinecraftListItem::new("list_create", preview.text("list_create"))
                .icon(MinecraftIconSet::Normal, "plus"),
            MinecraftListItem::new("list_import", preview.text("list_import"))
                .icon(MinecraftIconSet::Normal, "download"),
        ])
        .disabled(preview.disabled())
        .on_activate({
            let last_action = last_action.clone();
            move |event| {
                if let Some(key) = ["list_open", "list_create", "list_import"]
                    .into_iter()
                    .find(|key| *key == event.value)
                {
                    last_action.set(key);
                }
            }
        });
    let state = preview.clone();
    ui.view(move |ui| {
        ui.text(state.text(last_action.get())).font_size(13.0);
    });
    list_heading(ui, preview, "list_single");
    ui.list()
        .items(items())
        .selection_style(MinecraftListSelectionStyle::LeadingAccent)
        .divider(MinecraftListDivider::Full)
        .default_selection(Some(BIOMES[0].to_owned()))
        .show_indicator(true)
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_multiple");
    let selected_biomes = ui.state(vec![BIOMES[1].to_owned()]);
    ui.list()
        .items(items())
        .selection_style(MinecraftListSelectionStyle::Fill)
        .divider(MinecraftListDivider::Full)
        .bind_selection(selected_biomes)
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_inset_dividers");
    ui.list()
        .items(
            BIOMES[..3]
                .iter()
                .map(|&key| {
                    MinecraftListItem::new(key, preview.text(key))
                        .icon(MinecraftIconSet::Normal, "world")
                })
                .collect(),
        )
        .divider(MinecraftListDivider::Inset)
        .selection_style(MinecraftListSelectionStyle::LeadingAccent)
        .default_selection(Some(BIOMES[0].to_owned()))
        .show_indicator(false)
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_custom_content");
    let badge = preview.text("state_success");
    ui.list()
        .items(vec![
            MinecraftListItem::new(BIOMES[0], preview.text(BIOMES[0]))
                .description(preview.text("table_caption"))
                .leading_content(24.0, |ui| {
                    ui.icon("mc-world").icon_size(20.0).color(0xff83c76c);
                })
                .trailing_content(76.0, move |ui| {
                    ui.text(badge.clone())
                        .font_size(14.)
                        .color(0xff95cf83)
                        .wrap(true);
                }),
        ])
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_dynamic");
    let extra = ui.state(false);
    let selected = ui.state(BIOMES[0].to_owned());
    let content = preview.clone();
    ui.view({
        let extra = extra.clone();
        move |ui| {
            let items = BIOMES[..if extra.get() { 4 } else { 3 }]
                .iter()
                .map(|&key| {
                    MinecraftListItem::new(key, content.text(key)).interactive(key != BIOMES[1])
                })
                .collect();
            ui.list()
                .items(items)
                .divider(MinecraftListDivider::Full)
                .selection_style(MinecraftListSelectionStyle::Outline)
                .bind_selection(&selected)
                .show_indicator(false)
                .disabled(content.disabled());
        }
    });
    ui.button(preview.text("list_toggle_row"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            extra.set(!extra.peek());
        });
}

/** 在列表行中嵌入交互式滑块。 */
fn slider_rows(ui: &mut Ui, preview: &Preview) {
    list_heading(ui, preview, "list_slider_rows");
    let rows = [("settings_music", 65_u8, 0), ("settings_effects", 50, 4)]
        .into_iter()
        .map(|(key, initial, segments)| {
            let volume = ui.state(initial);
            let value = volume.clone();
            let label = preview.text(key);
            let title = label.clone();
            let locale = preview.locale.clone();
            let disabled = preview.disabled();
            let caption_disabled = disabled.clone();
            let caption = Binding::derive(move || {
                format!("{}  {}", title.get(), locale.get().percent(value.get()))
            });
            MinecraftListItem::new(key, label)
                .icon(MinecraftIconSet::Color, "sound-block")
                .content(move |ui| {
                    ui.text(caption.clone())
                        .wrap(true)
                        .disabled(caption_disabled.clone());
                })
                .footer_content(move |ui| {
                    ui.slider()
                        .frame(false)
                        .segments(segments)
                        .bind_value(&volume)
                        .disabled(disabled.clone());
                })
        })
        .collect();
    ui.list()
        .divider(MinecraftListDivider::Full)
        .disabled(preview.disabled())
        .items(rows);
}

/** 显示列表示例的分组标题。 */
pub(super) fn list_heading(ui: &mut Ui, preview: &Preview, label: &'static str) {
    ui.key(format!("text:{}", label), |ui| {
        ui.text(preview.text(label)).font_size(17.0);
    });
}
