//! 选择器和自动补全共用的选项及验证示例。

use minecraftui::{Binding, MinecraftSelectOption, Signal, Ui};

use crate::showcase::Preview;

pub(super) fn difficulty_options(preview: &Preview) -> Binding<Vec<MinecraftSelectOption>> {
    let content = preview.clone();
    Binding::derive(move || {
        ["option_easy", "option_normal", "option_hard"]
            .into_iter()
            .map(|key| {
                MinecraftSelectOption::new(key, content.text(key).get())
                    .disabled(key == "option_hard")
            })
            .collect()
    })
}

pub(super) fn validation_choice(
    ui: &mut Ui,
    preview: &Preview,
    options: Binding<Vec<MinecraftSelectOption>>,
    compose: impl Fn(&mut Ui, &Preview, Binding<Vec<MinecraftSelectOption>>, Signal<Option<String>>)
    + 'static,
) {
    let state = preview.clone();
    let selected = Signal::new(None);
    let error = preview.text("selection_required");
    ui.minecraft_form_field("validation")
        .label(preview.text("validation_example"))
        .required(true)
        .error(Binding::derive({
            let selected = selected.clone();
            move || {
                if selected.get().is_none() {
                    error.get()
                } else {
                    String::new()
                }
            }
        }))
        .content(move |ui| compose(ui, &state, options.clone(), selected.clone()));
}
