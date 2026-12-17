//! 独立折叠面板与面板组。

use minecraftui::{Layout, MinecraftExpansionPanel, MinecraftText, Node, Ui};

use super::list::BIOMES;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftExpansionPanel",
    group: Group::Navigation,
    icon: "add",
    supports_disabling: true,
    render: expansion_panel,
    properties: &[
        "title",
        "content",
        "default_open",
        "bind_open",
        "readonly",
        "value",
        "gap",
        "disabled",
        "title_content",
    ],
    events: &["on_change(FnMut(ValueChange<bool>))"],
    dsl: r#"
ui.minecraft_expansion_panel("options")
    .title("World options")
    .default_open(true)
    .content(|ui| { ui.minecraft_text("seed").text("Seed"); });
"#,
};

fn expansion_panel(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_expansion_panel("closed")
        .title(preview.text("scroll_one"))
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.minecraft_text("summary").text(content.text("banner"));
        });
    let content = preview.clone();
    ui.minecraft_expansion_panel("open")
        .title(preview.text("state_readonly"))
        .readonly(true)
        .default_open(true)
        .content(move |ui| {
            ui.minecraft_text("summary").text(content.text("banner"));
        });
    ui.minecraft_expansion_panel("disabled")
        .title(preview.text("state_disabled"))
        .disabled(true);
}

pub(in crate::showcase) const EXPANSION_PANELS_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftExpansionPanels",
    group: Group::Navigation,
    icon: "remove",
    supports_disabling: true,
    render: expansion_panels,
    properties: &[
        "panel",
        "multiple",
        "mandatory",
        "bind_open",
        "bind_opens",
        "readonly",
        "disabled",
        "gap",
    ],
    events: &["on_change(FnMut(ValueChange<Vec<MinecraftExpansionValue>>))"],
    dsl: r#"
ui.minecraft_expansion_panels("settings")
    .multiple(true)
    .panel("general", MinecraftExpansionPanel::new().title("General"))
    .panel("video", MinecraftExpansionPanel::new().title("Video"));
"#,
};

fn expansion_panels(ui: &mut Ui, preview: &Preview) {
    let make_panel = |key| {
        let content = preview.clone();
        MinecraftExpansionPanel::new()
            .title(preview.text(key))
            .content(move || {
                vec![Node::component(
                    "summary",
                    Layout::default(),
                    MinecraftText::new(content.text("banner")),
                )]
            })
    };
    ui.minecraft_expansion_panels("single")
        .mandatory(true)
        .disabled(preview.disabled())
        .panel("plains", make_panel(BIOMES[0]))
        .panel("forest", make_panel(BIOMES[1]));
    ui.minecraft_expansion_panels("multiple")
        .multiple(true)
        .disabled(preview.disabled())
        .panel("desert", make_panel(BIOMES[2]))
        .panel("taiga", make_panel(BIOMES[3]));
}
