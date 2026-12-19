//! 列表的选择模式与内容插槽。

use minecraftui::{
    Binding, Component, ComponentContext, Element, Label, Layout, MinecraftIcon, MinecraftIconSet,
    MinecraftListDivider, MinecraftListItem, MinecraftListItemExt, MinecraftListSelectionStyle,
    MinecraftListStyle, Node, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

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

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftList",
    group: Group::Navigation,
    icon: "list",
    supports_disabling: true,
    render: list,
    properties: &[
        "items",
        "mode",
        "icon_size",
        "style",
        "divider",
        "disabled",
        "compact",
        "selection_style",
        "show_radio",
        "bind_single",
        "bind_multiple",
    ],
    events: &["on_change(FnMut(MinecraftListEvent))"],
    dsl: r#"
use minecraftui::MinecraftListItemExt;

ui.minecraft_list("worlds")
    .icon_size(20.0)
    .style(MinecraftListStyle::Flat)
    .divider(MinecraftListDivider::Full)
    .items(vec![
        MinecraftListItem::new("forest", "Forest").icon(MinecraftIconSet::Normal, "world"),
        MinecraftListItem::new("desert", "Desert").icon(MinecraftIconSet::Normal, "star").icon_size(24.0),
    ])
    .bind_single(Signal::new("forest".to_owned()));

let volume = Signal::new(65_u8);
ui.minecraft_list("audio")
    .items(vec![MinecraftListItem::new("music", "Music")
        .bottom_content(move |ui| {
            ui.minecraft_slider("volume").frame(false).bind_value(volume.clone());
        })]);
"#,
};

fn list(ui: &mut Ui, preview: &Preview) {
    list_heading(ui, preview, "list_settings");
    let enabled = Signal::new(true);
    let locked = preview.disabled();
    ui.minecraft_list("preferences")
        .divider(MinecraftListDivider::Full)
        .disabled(preview.disabled())
        .items(vec![
            MinecraftListItem::new("music", preview.text("settings_music"))
                .icon(MinecraftIconSet::Color, "sound-block")
                .subtitle(preview.text("settings_music_desc"))
                .right_content(76.0, move |ui| {
                    ui.minecraft_switch("toggle")
                        .frame(false)
                        .bind_checked(enabled.clone())
                        .disabled(locked.clone());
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
    ui.minecraft_list("resources")
        .icon_size(28.0)
        .divider(MinecraftListDivider::Full)
        .disabled(preview.disabled())
        .items(
            resources
                .into_iter()
                .map(|(name, icon)| {
                    MinecraftListItem::new(name, preview.text(name))
                        .icon(MinecraftIconSet::Color, icon)
                        .subtitle(preview.text("state_success"))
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
    let last_action = Signal::new("list_no_action");
    ui.minecraft_list("actions")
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
        .on_change({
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
    ui.scope("last_action", move |ui| {
        ui.minecraft_text("name")
            .text(state.text(last_action.get()))
            .font_size(13.0);
    });
    list_heading(ui, preview, "list_single");
    ui.minecraft_list("single")
        .items(items())
        .selection_style(MinecraftListSelectionStyle::LeadingAccent)
        .divider(MinecraftListDivider::Full)
        .bind_single(Signal::new(BIOMES[0].into()))
        .show_radio(true)
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_multiple");
    ui.minecraft_list("multiple")
        .items(items())
        .selection_style(MinecraftListSelectionStyle::Fill)
        .divider(MinecraftListDivider::Full)
        .bind_multiple(Signal::new(vec![BIOMES[1].into()]))
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_inset_dividers");
    ui.minecraft_list("inset")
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
        .bind_single(Signal::new(BIOMES[0].into()))
        .show_radio(false)
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_slots");
    let badge = preview.text("state_success");
    ui.minecraft_list("slots")
        .items(vec![
            MinecraftListItem::new(BIOMES[0], preview.text(BIOMES[0]))
                .subtitle(preview.text("table_caption"))
                .left_slot(24.0, || {
                    Node::component(
                        "compass",
                        Layout::default(),
                        MinecraftIcon::named("mc-world")
                            .size(20.0)
                            .color(0xff83c76c),
                    )
                })
                .right_slot(76.0, move || {
                    Node::component("status", Layout::default(), ListStatus(badge.clone()))
                }),
        ])
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_dynamic");
    let extra = Signal::new(false);
    let selected = Signal::new(BIOMES[0].into());
    let content = preview.clone();
    ui.scope("dynamic_rows", {
        let extra = extra.clone();
        move |ui| {
            let items = BIOMES[..if extra.get() { 4 } else { 3 }]
                .iter()
                .map(|&key| {
                    MinecraftListItem::new(key, content.text(key)).interactive(key != BIOMES[1])
                })
                .collect();
            ui.minecraft_list("rows")
                .items(items)
                .divider(MinecraftListDivider::Full)
                .selection_style(MinecraftListSelectionStyle::Outline)
                .bind_single(selected.clone())
                .show_radio(false)
                .disabled(content.disabled());
        }
    });
    ui.minecraft_button("toggle_rows")
        .text(preview.text("list_toggle_row"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            extra.set(!extra.peek());
        });
}

fn slider_rows(ui: &mut Ui, preview: &Preview) {
    list_heading(ui, preview, "list_slider_rows");
    let rows = [("settings_music", 65_u8, 0), ("settings_effects", 50, 4)]
        .into_iter()
        .map(|(key, initial, segments)| {
            let volume = Signal::new(initial);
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
                    ui.minecraft_text("caption")
                        .text(caption.clone())
                        .wrap(true)
                        .disabled(caption_disabled.clone());
                })
                .bottom_content(move |ui| {
                    ui.minecraft_slider("volume")
                        .frame(false)
                        .segments(segments)
                        .bind_value(volume.clone())
                        .disabled(disabled.clone());
                })
        })
        .collect();
    ui.minecraft_list("sliders")
        .divider(MinecraftListDivider::Full)
        .disabled(preview.disabled())
        .items(rows);
}

struct ListStatus(Binding<String>);

impl Component for ListStatus {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        Label::new(self.0.clone(), cx.font_size(14.0), 0xff95cf83_u32)
            .centered()
            .wrap(true)
            .into()
    }
}

pub(super) fn list_heading(ui: &mut Ui, preview: &Preview, label: &'static str) {
    ui.minecraft_text(label)
        .text(preview.text(label))
        .font_size(17.0);
}
