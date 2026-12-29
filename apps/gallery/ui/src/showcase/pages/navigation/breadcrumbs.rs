/*! 面包屑路径与点击回调。 */

use minecraftui::{MinecraftBreadcrumbItem, Ui};

use super::list::BIOMES;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 面包屑页的路径与点击事件。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftBreadcrumbs",
    group: Group::Navigation,
    icon: "chevron-right",
    supports_disabling: true,
    render: breadcrumbs,
    properties: &["items", "divider", "font_size", "gap", "disabled"],
    events: &[],
    example: sample!(navigation::breadcrumbs),
};

/** 演示点击路径项进行导航。 */
fn breadcrumbs(ui: &mut Ui, preview: &Preview) {
    let current = ui.state(BIOMES[0]);
    ui.breadcrumbs()
        .items(vec![
            MinecraftBreadcrumbItem::new("home", preview.text("home")).on_activate({
                let current = current.clone();
                move |_| {
                    current.set(BIOMES[1]);
                }
            }),
            MinecraftBreadcrumbItem::new("world", preview.text("modal_title")),
            MinecraftBreadcrumbItem::new("biome", preview.text("biome")),
        ])
        .disabled(preview.disabled());
    ui.breadcrumbs().divider("→").items(vec![
        MinecraftBreadcrumbItem::new("home", preview.text("home")).disabled(true),
        MinecraftBreadcrumbItem::new("world", preview.text("modal_title")),
    ]);
    ui.view({
        let preview = preview.clone();
        move |ui| {
            ui.text(preview.text(current.get()));
        }
    });
}
