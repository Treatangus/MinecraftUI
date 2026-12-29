/*! 文件选择的按钮、拖放区域和验证示例。 */

use minecraftui::{MinecraftFileInputVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 文件选择页的类型限制和选择事件。 */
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
    example: sample!(forms::file_input),
};

/** 展示按钮、拖放区域与文件类型校验。 */
fn file_input(ui: &mut Ui, preview: &Preview) {
    ui.file_input()
        .label(preview.text("select_file"))
        .accept(".png,.jpg,.jpeg")
        .multiple(true)
        .variant(MinecraftFileInputVariant::Dropzone)
        .hint(preview.text("image_filter"))
        .disabled(preview.disabled());
    ui.file_input()
        .variant(MinecraftFileInputVariant::Compact)
        .disabled(preview.disabled());
    ui.file_input()
        .variant(MinecraftFileInputVariant::Button)
        .disabled(preview.disabled());
    ui.file_input()
        .prompt(preview.text("state_disabled"))
        .disabled(true);
    let state = preview.clone();
    ui.form_field()
        .label(preview.text("validation_example"))
        .required(true)
        .error(preview.text("file_required"))
        .content(move |ui| {
            ui.file_input()
                .variant(MinecraftFileInputVariant::Compact)
                .disabled(state.disabled());
        });
}
