/*! 自动补全的筛选、禁用和验证示例。 */

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::choice_examples::{difficulty_options, validation_choice};

/** 自动补全页的候选项和输入事件。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAutocomplete",
    group: Group::Forms,
    icon: "magnifying-glass",
    supports_disabling: true,
    render: autocomplete,
    properties: &[
        "options",
        "clearable",
        "bind_value",
        "leading_content",
        "trailing_content",
        "icon_size",
        "placeholder",
        "empty_text",
        "no_filter",
        "elevation",
        "readonly",
        "disabled",
        "default_value",
        "value",
        "leading_icon",
        "trailing_icon",
    ],
    events: &[
        "on_search(FnMut(String))",
        "on_change(FnMut(ValueChange<Option<String>>))",
        "on_clear(FnMut())",
    ],
    example: sample!(forms::autocomplete),
};

/** 展示输入筛选、禁用与校验反馈。 */
fn autocomplete(ui: &mut Ui, preview: &Preview) {
    let options = difficulty_options(preview);
    let suggestions = options.clone();
    ui.autocomplete()
        .clearable(true)
        .leading_icon("mc-magnifying-glass")
        .icon_size(20.0)
        .options(Binding::derive(move || {
            suggestions
                .get()
                .into_iter()
                .zip(["mc-home", "mc-world", "mc-warning"])
                .map(|(option, icon)| option.icon(icon))
                .collect::<Vec<_>>()
        }))
        .placeholder(preview.text("search"))
        .empty_text(preview.text("empty"))
        .disabled(preview.disabled());
    ui.autocomplete()
        .options(options.clone())
        .placeholder(preview.text("dropdown"))
        .no_filter(true)
        .disabled(preview.disabled());
    ui.text(preview.text("state_readonly"));
    ui.autocomplete()
        .default_value(Some("option_normal".into()))
        .options(options.clone())
        .readonly(true)
        .disabled(preview.disabled());
    ui.autocomplete()
        .options(options.clone())
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    validation_choice(ui, preview, options, |ui, state, options, selected| {
        ui.autocomplete()
            .bind_value(selected)
            .options(options)
            .placeholder(state.text("search"))
            .disabled(state.disabled());
    });
}
