//! 自动补全的筛选、禁用和验证示例。

use minecraftui::{Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::choice_examples::{difficulty_options, validation_choice};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAutocomplete",
    group: Group::Forms,
    icon: "magnifying-glass",
    supports_disabling: true,
    render: autocomplete,
    properties: &[
        "options",
        "placeholder",
        "empty_text",
        "no_filter",
        "elevation",
        "readonly",
        "disabled",
    ],
    events: &[
        "on_search(FnMut(String))",
        "on_change(FnMut(ValueChange<Option<String>>))",
    ],
    dsl: r#"
ui.minecraft_autocomplete("biome", Signal::new(None))
    .placeholder("Search")
    .options(vec![MinecraftSelectOption::new("forest", "Forest")]);
"#,
};

fn autocomplete(ui: &mut Ui, preview: &Preview) {
    let options = difficulty_options(preview);
    ui.minecraft_autocomplete("find", Signal::new(None))
        .options(options.clone())
        .placeholder(preview.text("search"))
        .empty_text(preview.text("empty"))
        .disabled(preview.disabled());
    ui.minecraft_autocomplete("no_filter", Signal::new(None))
        .options(options.clone())
        .placeholder(preview.text("dropdown"))
        .no_filter(true)
        .disabled(preview.disabled());
    ui.minecraft_text("readonly_label")
        .text(preview.text("state_readonly"));
    ui.minecraft_autocomplete("readonly", Signal::new(Some("option_normal".into())))
        .options(options.clone())
        .readonly(true)
        .disabled(preview.disabled());
    ui.minecraft_autocomplete("disabled", Signal::new(None))
        .options(options.clone())
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    validation_choice(ui, preview, options, |ui, state, options, selected| {
        ui.minecraft_autocomplete("required_search", selected)
            .options(options)
            .placeholder(state.text("search"))
            .disabled(state.disabled());
    });
}
