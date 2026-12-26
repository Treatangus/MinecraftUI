/*! 组合模组的主开关和独立操作菜单。 */
use minecraftui::{Density, MinecraftMenuItem, Ui};

/** 整行只切换启用状态，独立的菜单按钮处理恢复默认操作。 */
pub fn mod_row(
    ui: &mut Ui,
    zh: bool,
    density: Density,
    title: &'static str,
    version: &'static str,
    enabled: &minecraftui::Signal<bool>,
) {
    let inset = ui.provide(density, |ui| crate::settings::padding(ui));
    ui.row()
        .padding(inset)
        .gap(4.)
        .align(minecraftui::CrossAxisAlignment::Center)
        .wrap(true)
        .accessibility_label(title)
        .bind_toggle(minecraftui::SemanticRole::Switch, enabled, |_| {})
        .content(|ui| {
            ui.image(minecraftui::ImageSource::named("gallery:pack"))
                .size((28., 28.));
            ui.column().gap(3.).content(|ui| {
                ui.text(title).font_size(15.).wrap(true);
                ui.text(version).font_size(13.).color(0xffc8c9ca);
            });
            ui.switch().indicator(enabled);
            let flag = enabled.clone();
            ui.menu()
                .width(36.)
                .height(36.)
                .trigger_content(move |ui, expanded| {
                    ui.icon_button()
                        .icon("mc-menu")
                        .size((36., 36.))
                        .accessibility_label(if zh { "模组操作" } else { "Mod actions" })
                        .on_activate(move |_| {
                            expanded.set(!expanded.peek());
                        });
                })
                .items(vec![
                    MinecraftMenuItem::new(if zh { "恢复默认" } else { "Reset" }).on_activate(
                        move |_| {
                            flag.set(true);
                        },
                    ),
                ]);
        });
}
