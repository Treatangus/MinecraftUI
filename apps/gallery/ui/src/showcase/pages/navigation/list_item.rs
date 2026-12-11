//! 交互、静态与禁用列表项。

use minecraftui::{Binding, MinecraftIconSet, Signal, Ui};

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
        "subtitle",
        "icon",
        "icon_right",
        "left_content",
        "right_content",
        "interactive",
        "disabled",
    ],
    events: &["on_click(FnMut(InputSource))"],
    dsl: r#"
ui.minecraft_list_item("forest", "world_forest")
    .label("Forest")
    .subtitle("Survival")
    .icon(MinecraftIconSet::Normal, "world")
    .on_click(|_| { /* Open world */ });
"#,
};

fn list_item(ui: &mut Ui, preview: &Preview) {
    let active = Signal::new(false);
    let selected = active.clone();
    ui.minecraft_list_item("interactive", "plains")
        .label(preview.text("scroll_one"))
        .subtitle(preview.text("table_caption"))
        .icon(MinecraftIconSet::Normal, "world")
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
    ui.minecraft_list_item("disabled", "locked")
        .label(preview.text("state_disabled"))
        .disabled(true);
}
