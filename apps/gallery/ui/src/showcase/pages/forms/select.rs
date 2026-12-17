//! 下拉、对话框、选项图标、只读和验证示例。

use minecraftui::{Binding, MinecraftSelectOption, MinecraftSelectPresentation, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::choice_examples::{difficulty_options, validation_choice};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSelect",
    group: Group::Forms,
    icon: "filter",
    supports_disabling: true,
    render: select,
    properties: &[
        "options",
        "icon_size",
        "label",
        "presentation",
        "placeholder",
        "empty_text",
        "elevation",
        "readonly",
        "disabled",
    ],
    events: &["on_change(FnMut(ValueChange<Option<String>>))"],
    dsl: r#"
let difficulty = Signal::new(Some("easy".to_owned()));
ui.minecraft_select("difficulty", difficulty)
    .label("Difficulty")
    .presentation(MinecraftSelectPresentation::Auto)
    .icon_size(24.0)
    .options(vec![
        MinecraftSelectOption::new("easy", "Easy").icon("mc-home").icon_size(18.0),
        MinecraftSelectOption::new("normal", "Normal").icon("mc-world"),
        MinecraftSelectOption::new("hard", "Hard").icon("mc-warning"),
    ]);
"#,
};

fn select(ui: &mut Ui, preview: &Preview) {
    let options = difficulty_options(preview);
    let difficulty = Signal::new(Some("option_normal".into()));
    // 同一个选中值可交给两种展示方式，切换其中一项时同步另一项。
    for (id, label, presentation) in [
        (
            "anchored",
            "select_dropdown",
            MinecraftSelectPresentation::Dropdown,
        ),
        (
            "dialog",
            "select_dialog",
            MinecraftSelectPresentation::Dialog,
        ),
    ] {
        ui.minecraft_text(label).text(preview.text(label));
        ui.minecraft_select(id, difficulty.clone())
            .options(options.clone())
            .label(preview.text("dropdown"))
            .placeholder(preview.text("dropdown"))
            .empty_text(preview.text("empty"))
            .presentation(presentation)
            .disabled(preview.disabled());
    }
    ui.minecraft_text("shared")
        .text(preview.text("select_shared"))
        .font_size(13.0);
    ui.minecraft_text("auto_label")
        .text(preview.text("select_auto"));
    ui.minecraft_select("auto", Signal::new(Some("option_normal".into())))
        .options(options.clone())
        .label(preview.text("dropdown"))
        .presentation(MinecraftSelectPresentation::Auto)
        .disabled(preview.disabled());
    icon_examples(ui, preview);

    ui.minecraft_text("readonly_label")
        .text(preview.text("state_readonly"));
    ui.minecraft_select("readonly", Signal::new(Some("option_easy".into())))
        .options(options.clone())
        .readonly(true)
        .disabled(preview.disabled());
    ui.minecraft_select("disabled", Signal::new(None))
        .options(options.clone())
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    validation_choice(ui, preview, options, |ui, state, options, selected| {
        ui.minecraft_select("required_select", selected)
            .options(options)
            .placeholder(state.text("dropdown"))
            .disabled(state.disabled());
    });
}

fn icon_examples(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let options = Binding::derive(move || {
        [
            ("option_easy", "mc-home"),
            ("option_normal", "mc-world"),
            ("option_hard", "mc-warning"),
        ]
        .into_iter()
        .map(|(key, icon)| {
            MinecraftSelectOption::new(key, content.text(key).get())
                .icon(icon)
                .disabled(key == "option_hard")
        })
        .collect::<Vec<_>>()
    });
    for (id, label, presentation) in [
        (
            "anchored_icons",
            "select_dropdown_icons",
            MinecraftSelectPresentation::Dropdown,
        ),
        (
            "dialog_icons",
            "select_dialog_icons",
            MinecraftSelectPresentation::Dialog,
        ),
    ] {
        ui.minecraft_text(label).text(preview.text(label));
        ui.minecraft_select(id, Signal::new(Some("option_normal".into())))
            .icon_size(if presentation == MinecraftSelectPresentation::Dialog {
                28.0
            } else {
                20.0
            })
            .options(options.clone())
            .label(preview.text("dropdown"))
            .presentation(presentation)
            .disabled(preview.disabled());
    }
}
