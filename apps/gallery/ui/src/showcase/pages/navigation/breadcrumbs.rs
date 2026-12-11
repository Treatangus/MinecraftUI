//! 面包屑路径与点击回调。

use minecraftui::{MinecraftBreadcrumbItem, Signal, Ui};

use super::list::BIOMES;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftBreadcrumbs",
    group: Group::Navigation,
    icon: "chevron-right",
    supports_disabling: true,
    render: breadcrumbs,
    properties: &["items", "divider", "font_size", "gap", "disabled"],
    events: &[],
    dsl: r#"
ui.minecraft_breadcrumbs("path")
    .items(vec![
        MinecraftBreadcrumbItem::new("home", "Home"),
        MinecraftBreadcrumbItem::new("worlds", "Worlds"),
    ])
    .divider("/");
"#,
};

fn breadcrumbs(ui: &mut Ui, preview: &Preview) {
    let current = Signal::new(BIOMES[0]);
    ui.minecraft_breadcrumbs("path")
        .items(vec![
            MinecraftBreadcrumbItem::new("home", preview.text("home")).on_click({
                let current = current.clone();
                move |_| {
                    current.set(BIOMES[1]);
                }
            }),
            MinecraftBreadcrumbItem::new("world", preview.text("modal_title")),
            MinecraftBreadcrumbItem::new("biome", preview.text("biome")),
        ])
        .disabled(preview.disabled());
    ui.minecraft_breadcrumbs("arrow_path")
        .divider("→")
        .items(vec![
            MinecraftBreadcrumbItem::new("home", preview.text("home")).disabled(true),
            MinecraftBreadcrumbItem::new("world", preview.text("modal_title")),
        ]);
    ui.scope("latest", {
        let preview = preview.clone();
        move |ui| {
            ui.minecraft_text("name").text(preview.text(current.get()));
        }
    });
}
