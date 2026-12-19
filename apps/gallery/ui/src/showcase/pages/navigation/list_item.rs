//! 交互、静态与禁用列表项。

use minecraftui::{
    Binding, MinecraftIconSet, MinecraftListStyle, MinecraftProgressStyle, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftListItem",
    group: Group::Navigation,
    icon: "object",
    supports_disabling: true,
    render: list_item,
    properties: &[
        "label",
        "style",
        "font_size",
        "compact",
        "subtitle",
        "icon",
        "icon_size",
        "icon_right",
        "left_content",
        "content",
        "right_content",
        "bottom_content",
        "interactive",
        "disabled",
    ],
    events: &["on_click(FnMut(InputSource))"],
    dsl: r#"
ui.minecraft_list_item("forest", "world_forest")
    .label("Forest")
    .subtitle("Survival")
    .icon(MinecraftIconSet::Normal, "world")
    .icon_size(28.0)
    .on_click(|_| { /* Open world */ });

ui.minecraft_list_item("usage", "storage")
    .label("Storage")
    .icon(MinecraftIconSet::Color, "storage")
    .content(|ui| {
        ui.minecraft_text("space").text("Storage  64 / 100 MB").wrap(true);
    })
    .bottom_content(|ui| {
        ui.minecraft_progress("used").value(64.0).show_value(false);
    });
"#,
};

fn list_item(ui: &mut Ui, preview: &Preview) {
    let active = Signal::new(false);
    let enabled = Signal::new(true);
    let disabled = preview.disabled();
    ui.minecraft_list_item("setting", "music")
        .label(preview.text("settings_music"))
        .subtitle(preview.text("settings_music_desc"))
        .icon(MinecraftIconSet::Color, "sound-block")
        .disabled(disabled.clone())
        .right_content(76.0, move |ui| {
            ui.minecraft_switch("switch")
                .frame(false)
                .bind_checked(enabled.clone())
                .disabled(disabled.clone());
        });
    let selected = active.clone();
    ui.minecraft_list_item("interactive", "plains")
        .label(preview.text("scroll_one"))
        .subtitle(preview.text("table_caption"))
        .style(MinecraftListStyle::Raised)
        .icon(MinecraftIconSet::Normal, "world")
        .icon_right(MinecraftIconSet::Normal, "chevron-right")
        .icon_size(28.0)
        .disabled(preview.disabled())
        .on_click(move |_| {
            selected.set(!selected.peek());
        });
    let (first, second) = (preview.text("scroll_two"), preview.text("scroll_three"));
    ui.minecraft_list_item("static", "terrain")
        .label(Binding::derive(move || {
            if active.get() {
                first.get()
            } else {
                second.get()
            }
        }))
        .interactive(false);
    let storage = preview.text("settings_storage");
    let usage = Binding::derive({
        let storage = storage.clone();
        move || format!("{}  64 / 100 MB", storage.get())
    });
    let disabled = preview.disabled();
    ui.minecraft_list_item("usage", "storage")
        .label(storage)
        .icon(MinecraftIconSet::Color, "storage")
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.minecraft_text("space")
                .text(usage.clone())
                .wrap(true)
                .disabled(disabled.clone());
        })
        .bottom_content(|ui| {
            ui.minecraft_progress("used")
                .style(MinecraftProgressStyle::Minimal)
                .value(64.0)
                .show_value(false);
        })
        .interactive(false);
    ui.minecraft_list_item("disabled", "locked")
        .label(preview.text("state_disabled"))
        .icon(MinecraftIconSet::Normal, "locked")
        .disabled(true);
}
