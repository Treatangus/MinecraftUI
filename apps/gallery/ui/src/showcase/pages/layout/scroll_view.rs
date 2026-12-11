//! 普通滚动与虚拟列表。

use minecraftui::{Binding, Layout, MinecraftText, Node, Signal, Ui};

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
        "disabled",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_scroll_view("scroll")
    .height(120.0)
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
    ui.minecraft_scroll_view("biomes")
        .height(145.0)
        .items(BIOMES.map(|key| preview.text(key)).into())
        .bind_offset(offset.clone())
        .disabled(preview.disabled());
    scroll_reset(ui, preview, offset);
    let content = preview.clone();
    ui.minecraft_panel("inputs")
        .title(preview.text("scroll_form"))
        .content(move |ui| {
            ui.minecraft_scroll_view("fields")
                .height(160.0)
                .gap(6.0)
                .disabled(content.disabled())
                .content(|ui| {
                    for name in [BIOMES[0], BIOMES[1], BIOMES[2], BIOMES[3]] {
                        ui.minecraft_text_field(name)
                            .placeholder(content.text(name))
                            .disabled(content.disabled());
                    }
                });
        });
    ui.minecraft_scroll_view("disabled")
        .height(92.0)
        .items(BIOMES.map(|key| preview.text(key)).into())
        .disabled(true);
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
.height(140.0)
.overscan(4);
"#,
};

fn virtual_scroll(ui: &mut Ui, preview: &Preview) {
    let offset = Signal::new(0.0);
    let content = preview.clone();
    ui.minecraft_virtual_scroll("virtual", 1_000, 32.0, move |index| {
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
            MinecraftText::new(label),
        )
    })
    .height(160.0)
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
