/*! 用展开面板和可见性组合粒子设置。 */
use minecraftui::{Binding, Density, Ui};

/** 隐藏仍保留滑块的值，重新启用后恢复之前的选择。 */
pub fn particles(ui: &mut Ui, zh: bool, density: Density, enabled: &minecraftui::Signal<bool>) {
    let enabled = enabled.clone();
    ui.expansion_panel()
        .density(density)
        .default_open(true)
        .title(if zh { "高级设置" } else { "Advanced" })
        .content(move |ui| {
            let enabled = enabled.clone();
            ui.section().density(density).content(move |ui| {
                crate::settings::switch_item(
                    ui,
                    if zh { "粒子效果" } else { "Particles" },
                    None,
                    &enabled,
                    false,
                    |_| {},
                );
                let flag = enabled.clone();
                ui.expansion_panel()
                    .default_open(true)
                    .title(if zh { "粒子数量" } else { "Particle count" })
                    .animate_expansion(
                        Binding::derive(move || flag.get()),
                        minecraftui::Motion::EXPAND,
                    )
                    .content(|ui| {
                        ui.slider().segments(4).default_value(50.);
                    });
            });
        });
}
