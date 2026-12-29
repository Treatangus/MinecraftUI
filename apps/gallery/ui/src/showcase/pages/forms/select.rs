/*! 下拉、对话框、选项图标、只读和验证示例。 */

use minecraftui::{Binding, MinecraftSelectOption, MinecraftSelectPresentation, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

use super::choice_examples::{difficulty_options, validation_choice};

/** 选择框页的选项与弹出方式配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftSelect",
    group: Group::Forms,
    icon: "filter",
    supports_disabling: true,
    render: select,
    properties: &[
        "height",
        "bind_value",
        "leading_icon",
        "expand_icon",
        "current_content",
        "options",
        "icon_size",
        "label",
        "presentation",
        "placeholder",
        "empty_text",
        "elevation",
        "readonly",
        "disabled",
        "default_value",
        "value",
    ],
    events: &["on_change(FnMut(ValueChange<Option<String>>))"],
    example: sample!(forms::select),
};

/** 展示下拉列表、选择对话框和只读状态。 */
fn select(ui: &mut Ui, preview: &Preview) {
    let options = difficulty_options(preview);
    let difficulty = ui.state(Some("option_normal".into()));
    /* 同一个选中值可交给两种展示方式，切换其中一项时同步另一项。 */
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
        ui.key(format!("text:{}", label), |ui| {
            ui.text(preview.text(label));
        });
        ui.key(format!("select:{}", id), |ui| {
            ui.select()
                .bind_value(&difficulty)
                .height(if presentation == MinecraftSelectPresentation::Dropdown {
                    34.0
                } else {
                    48.0
                })
                .options(options.clone())
                .label(preview.text("dropdown"))
                .placeholder(preview.text("dropdown"))
                .empty_text(preview.text("empty"))
                .presentation(presentation)
                .disabled(preview.disabled());
        });
    }
    ui.text(preview.text("select_shared")).font_size(13.0);
    ui.text(preview.text("select_auto"));
    ui.select()
        .default_value(Some("option_normal".into()))
        .options(options.clone())
        .label(preview.text("dropdown"))
        .presentation(MinecraftSelectPresentation::Auto)
        .disabled(preview.disabled());
    icon_examples(ui, preview);

    ui.text(preview.text("state_readonly"));
    ui.select()
        .default_value(Some("option_easy".into()))
        .options(options.clone())
        .readonly(true)
        .disabled(preview.disabled());
    ui.select()
        .options(options.clone())
        .placeholder(preview.text("state_disabled"))
        .disabled(true);
    validation_choice(ui, preview, options, |ui, state, options, selected| {
        ui.select()
            .bind_value(selected)
            .options(options)
            .placeholder(state.text("dropdown"))
            .disabled(state.disabled());
    });
}

/** 构建带图标的选择框选项。 */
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
        ui.key(format!("text:{}", label), |ui| {
            ui.text(preview.text(label));
        });
        ui.key(format!("select:{}", id), |ui| {
            ui.select()
                .default_value(Some("option_normal".into()))
                .icon_size(if presentation == MinecraftSelectPresentation::Dialog {
                    28.0
                } else {
                    20.0
                })
                .options(options.clone())
                .label(preview.text("dropdown"))
                .presentation(presentation)
                .disabled(preview.disabled());
        });
    }
}
