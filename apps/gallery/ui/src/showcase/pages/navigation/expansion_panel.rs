/*! 独立折叠面板与面板组。 */

use minecraftui::{Layout, MinecraftExpansionPanel, MinecraftText, Node, Ui};

use super::list::BIOMES;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 单个折叠面板页的展开配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftExpansionPanel",
    group: Group::Navigation,
    icon: "add",
    supports_disabling: true,
    render: expansion_panel,
    properties: &[
        "leading_icon",
        "summary",
        "description",
        "leading_content",
        "trailing_content",
        "actions",
        "action_icon",
        "expand_icon",
        "open",
        "frame",
        "header_height",
        "content_padding",
        "density",
        "divider",
        "title",
        "content",
        "default_open",
        "bind_open",
        "readonly",
        "gap",
        "disabled",
        "title_content",
    ],
    events: &["on_change(FnMut(ValueChange<bool>))"],
    example: sample!(navigation::expansion_panel),
};

/** 展示单个面板的展开与收起。 */
fn expansion_panel(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.expansion_panel()
        .title(preview.text("scroll_one"))
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.text(content.text("banner"));
        });
    let content = preview.clone();
    ui.expansion_panel()
        .title(preview.text("state_readonly"))
        .readonly(true)
        .default_open(true)
        .content(move |ui| {
            ui.text(content.text("banner"));
        });
    ui.expansion_panel()
        .title(preview.text("state_disabled"))
        .disabled(true);
}

/** 折叠面板组页的联动属性。 */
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
    example: sample!(navigation::expansion_panels),
};

/** 展示多个折叠面板的协调展开行为。 */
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
    ui.expansion_panels()
        .mandatory(true)
        .disabled(preview.disabled())
        .panel("plains", make_panel(BIOMES[0]))
        .panel("forest", make_panel(BIOMES[1]));
    ui.expansion_panels()
        .multiple(true)
        .disabled(preview.disabled())
        .panel("desert", make_panel(BIOMES[2]))
        .panel("taiga", make_panel(BIOMES[3]));
}
