//! 普通滚动与虚拟列表。

use super::example_support::{demo_heading, demo_height};
use minecraftui::{
    Binding, Layout, Length, MinecraftIconSet, MinecraftListItem, MinecraftScrollbarMode,
    MinecraftScrollbarPlacement, Node, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::pages::navigation::list::BIOMES;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftScrollView",
    group: Group::Layout,
    icon: "scale",
    supports_disabling: true,
    render: scroll_view,
    properties: &[
        "items",
        "content",
        "gap",
        "bind_offset",
        "font_size",
        "frame",
        "scrollbar",
        "scrollbar_placement",
        "disabled",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_scroll_view("scroll")
    .height(Length::Auto)
    .max_height(320.0)
    .scrollbar(MinecraftScrollbarMode::Auto)
    .scrollbar_placement(MinecraftScrollbarPlacement::OverlayWithTrack)
    .gap(6.0)
    .content(|ui| {
        ui.minecraft_text_field("name").placeholder("World name");
        for index in 0..12 {
            ui.minecraft_text(index.to_string()).text(format!("Row {index}"));
        }
    });
"#,
};

fn scroll_view(ui: &mut Ui, preview: &Preview) {
    let offset = Signal::new(0.0);
    let height = demo_height(preview);
    let always = Signal::new(false);
    let overlay = Signal::new(true);
    ui.minecraft_switch("scroll_always")
        .text(preview.text("scroll_always"))
        .bind_checked(always.clone())
        .disabled(preview.disabled());
    ui.minecraft_switch("scroll_overlay")
        .text(preview.text("scroll_overlay"))
        .bind_checked(overlay.clone())
        .disabled(preview.disabled());
    let list = preview.clone();
    let position = offset.clone();
    ui.scope("scroll_mode", move |ui| {
        let mode = if always.get() {
            MinecraftScrollbarMode::Always
        } else {
            MinecraftScrollbarMode::Auto
        };
        let placement = if overlay.get() {
            MinecraftScrollbarPlacement::OverlayWithTrack
        } else {
            MinecraftScrollbarPlacement::Reserved
        };
        ui.minecraft_scroll_view("biomes")
            .height(Length::Auto)
            .max_height(height)
            .scrollbar(mode)
            .scrollbar_placement(placement)
            .font_size(18.0)
            .items(
                BIOMES
                    .into_iter()
                    .cycle()
                    .take(18)
                    .map(|key| list.text(key))
                    .collect(),
            )
            .bind_offset(position.clone())
            .disabled(list.disabled());
    });
    scroll_reset(ui, preview, offset);
    let content = preview.clone();
    ui.minecraft_panel("inputs")
        .title(preview.text("scroll_form"))
        .content(move |ui| {
            ui.minecraft_scroll_view("fields")
                .height(height)
                .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
                .gap(10.0)
                .disabled(content.disabled())
                .content(|ui| {
                    for name in BIOMES {
                        ui.minecraft_text_field(name)
                            .placeholder(content.text(name))
                            .disabled(content.disabled());
                    }
                });
        });
    demo_heading(ui, preview, "scroll_hidden");
    ui.minecraft_scroll_view("hidden")
        .height(height)
        .scrollbar(MinecraftScrollbarMode::Hidden)
        .disabled(preview.disabled())
        .content(|ui| {
            for key in BIOMES {
                ui.minecraft_list_item(key, key)
                    .label(preview.text(key))
                    .icon(MinecraftIconSet::Normal, "world")
                    .subtitle(preview.text("table_caption"));
            }
        });
    demo_heading(ui, preview, "scroll_framed");
    ui.minecraft_scroll_view("framed")
        .height(height)
        .frame(true)
        .items(
            BIOMES
                .into_iter()
                .cycle()
                .take(20)
                .map(|key| preview.text(key))
                .collect(),
        )
        .disabled(preview.disabled());
}

pub(in crate::showcase) const VIRTUAL_SCROLL_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftVirtualScroll",
    group: Group::Layout,
    icon: "reload",
    supports_disabling: true,
    render: virtual_scroll,
    properties: &[
        "height",
        "size",
        "overscan",
        "scrollbar",
        "scrollbar_placement",
        "item_key",
        "bind_offset",
        "disabled",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_virtual_scroll("seed_rows", 1_000, 32.0, |index| {
    Node::component(
        index.to_string(), Layout::default(),
        MinecraftText::new(format!("Seed {index}")),
    )
})
.height(340.0)
.scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
.overscan(4);
"#,
};

fn virtual_scroll(ui: &mut Ui, preview: &Preview) {
    let offset = Signal::new(0.0);
    let content = preview.clone();
    ui.minecraft_virtual_scroll("virtual", 1_000, 52.0, move |index| {
        let locale = content.locale.clone();
        let name = content.text(BIOMES[index % BIOMES.len()]);
        let label = Binding::derive(move || {
            format!(
                "{}  {}",
                locale.get().number((index + 1) as u32),
                name.get()
            )
        });
        Node::component(
            index.to_string(),
            Layout::default(),
            MinecraftListItem::new(index.to_string(), label).icon(
                MinecraftIconSet::Normal,
                if index % 2 == 0 { "world" } else { "star" },
            ),
        )
    })
    .height(demo_height(preview) + 40.0)
    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
    .overscan(3)
    .bind_offset(offset.clone())
    .disabled(preview.disabled());
    scroll_reset(ui, preview, offset);
}

fn scroll_reset(ui: &mut Ui, preview: &Preview, offset: Signal<f32>) {
    ui.minecraft_link("first")
        .text(preview.text("back_to_first_row"))
        .disabled(preview.disabled())
        .on_click(move || {
            offset.set(0.0);
        });
}
