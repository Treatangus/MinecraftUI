//! 文件选择的按钮、拖放区域和验证示例。

use minecraftui::{MinecraftFileInputVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftFileInput",
    group: Group::Forms,
    icon: "folder-open",
    supports_disabling: true,
    render: file_input,
    properties: &[
        "bind_files",
        "accept",
        "variant",
        "multiple",
        "required",
        "readonly",
        "disabled",
        "label",
        "description",
        "hint",
        "prompt",
        "invalid_text",
        "failure_text",
        "required_text",
    ],
    events: &["on_change(FnMut(ValueChange<Vec<MinecraftSelectedFile>>))"],
    dsl: r#"
let picker = MinecraftFilePicker::default();
ui.minecraft_file_input("images", picker.clone())
    .accept(".png,.jpg")
    .multiple(true)
    .variant(MinecraftFileInputVariant::Compact);
"#,
};

fn file_input(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_file_input("images", preview.picker.clone())
        .label(preview.text("select_file"))
        .prompt(preview.text("select_file"))
        .accept(".png,.jpg,.jpeg")
        .multiple(true)
        .variant(MinecraftFileInputVariant::Dropzone)
        .hint(preview.text("image_filter"))
        .invalid_text(preview.text("unsupported_file"))
        .failure_text(preview.text("file_error"))
        .disabled(preview.disabled());
    ui.minecraft_file_input("compact", preview.picker.clone())
        .prompt(preview.text("select_file"))
        .variant(MinecraftFileInputVariant::Compact)
        .disabled(preview.disabled());
    ui.minecraft_file_input("button", preview.picker.clone())
        .prompt(preview.text("select_file"))
        .variant(MinecraftFileInputVariant::Button)
        .disabled(preview.disabled());
    ui.minecraft_file_input("disabled", preview.picker.clone())
        .prompt(preview.text("state_disabled"))
        .disabled(true);
    let state = preview.clone();
    ui.minecraft_form_field("validation")
        .label(preview.text("validation_example"))
        .required(true)
        .error(preview.text("file_required"))
        .content(move |ui| {
            ui.minecraft_file_input("required_resources", state.picker.clone())
                .prompt(state.text("select_file"))
                .variant(MinecraftFileInputVariant::Compact)
                .disabled(state.disabled());
        });
}
