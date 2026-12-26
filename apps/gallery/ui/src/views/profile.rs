/*! 组合头像、文本框和提交按钮，隔离编辑中的草稿。 */
use minecraftui::{Binding, Density, Ui};

/** 已保存的名称由父页面提供，输入中的草稿由此视图维护。 */
pub fn profile_editor(
    ui: &mut Ui,
    zh: bool,
    density: Density,
    saved: &minecraftui::Signal<String>,
) {
    let name = ui.state(saved.peek());
    let label = saved.clone();
    let inset = ui.provide(density, |ui| crate::settings::padding(ui));
    ui.column().padding(inset).gap(6.).content(|ui| {
        ui.row()
            .align(minecraftui::CrossAxisAlignment::Center)
            .wrap(true)
            .gap(8.)
            .content(|ui| {
                let initial = saved.clone();
                ui.avatar()
                    .text(Binding::derive(move || {
                        initial
                            .get()
                            .chars()
                            .next()
                            .unwrap_or('?')
                            .to_uppercase()
                            .to_string()
                    }))
                    .size((40., 40.));
                ui.text(Binding::derive(move || label.get()))
                    .min_width(64.)
                    .wrap(true);
                ui.chip(if zh { "本地" } else { "Local" })
                    .width(70.)
                    .compact(true)
                    .display_only(true);
            });
        ui.text_field()
            .max_length(24)
            .show_counter(true)
            .bind_text(&name);
        let source = name.clone();
        let target = saved.clone();
        let draft = source.clone();
        let previous = target.clone();
        ui.button(if zh { "保存名称" } else { "Save name" })
            .variant(minecraftui::MinecraftButtonVariant::Primary)
            .disabled(Binding::derive(move || {
                let name = draft.get();
                name.trim().is_empty() || name.trim() == previous.get()
            }))
            .on_activate(move |_| {
                let value = source.peek();
                if !value.trim().is_empty() {
                    target.set(value.trim().to_owned());
                }
            });
    });
}
