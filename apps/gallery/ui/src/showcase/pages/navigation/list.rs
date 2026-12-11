//! 列表的选择模式与内容插槽。

use minecraftui::{
    Binding, Component, ComponentContext, Element, Label, Layout, MinecraftIcon, MinecraftIconSet,
    MinecraftListItem, Node, Signal, Ui,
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
        "compact",
        "selection_style",
        "show_radio",
        "bind_single",
        "bind_multiple",
    ],
    events: &["on_change(FnMut(MinecraftListEvent))"],
    dsl: r#"
ui.minecraft_list("worlds")
    .items(vec![
        MinecraftListItem::new("forest", "Forest"),
        MinecraftListItem::new("desert", "Desert"),
    ])
    .bind_single(Signal::new("forest".to_owned()));
"#,
};

fn list(ui: &mut Ui, preview: &Preview) {
    let items = || {
        BIOMES[..3]
            .iter()
            .map(|&key| MinecraftListItem::new(key, preview.text(key)).disabled(key == BIOMES[2]))
            .collect()
    };
    list_heading(ui, preview, "list_action");
    let last_action = Signal::new("list_no_action");
    ui.minecraft_list("actions")
        .items(vec![
            MinecraftListItem::new("list_open", preview.text("list_open")),
            MinecraftListItem::new("list_create", preview.text("list_create"))
                .icon(MinecraftIconSet::Normal, "plus"),
            MinecraftListItem::new("list_import", preview.text("list_import"))
                .icon_right(MinecraftIconSet::Normal, "download"),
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
        .bind_single(Signal::new(BIOMES[0].into()))
        .show_radio(true)
        .disabled(preview.disabled());
    list_heading(ui, preview, "list_multiple");
    ui.minecraft_list("multiple")
        .items(items())
        .bind_multiple(Signal::new(vec![BIOMES[1].into()]))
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
                .right_slot(56.0, move || {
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

struct ListStatus(Binding<String>);

impl Component for ListStatus {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Label::new(self.0.clone(), 12.0, 0xff83c76c_u32)
            .centered()
            .into()
    }
}

pub(super) fn list_heading(ui: &mut Ui, preview: &Preview, label: &'static str) {
    ui.minecraft_text(label)
        .text(preview.text(label))
        .font_size(17.0);
}
