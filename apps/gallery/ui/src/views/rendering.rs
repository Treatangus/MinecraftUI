/*! 同一行内的文字和选择框按可用宽度换行，控件的逻辑父级保持不变。 */
use minecraftui::{CrossAxisAlignment, Density, MinecraftSelectOption, Ui};

/** 组合全屏开关、渲染选项和视距滑块。调用者持有全屏状态。 */
pub fn display_settings(
    ui: &mut Ui,
    zh: bool,
    density: Density,
    fullscreen: &minecraftui::Signal<bool>,
) {
    let fullscreen = fullscreen.clone();
    let distance = ui.state(12.0_f64);
    ui.section()
        .density(density)
        .title(if zh { "显示" } else { "Display" })
        .content(move |ui| {
            let inset = crate::settings::padding(ui);
            ui.row()
                .grouped(inset.left)
                .padding(inset)
                .wrap(true)
                .gap(8.)
                .align(CrossAxisAlignment::Center)
                .content(|ui| {
                    crate::settings::caption(ui, if zh { "渲染器" } else { "Renderer" }, None);
                    ui.select()
                        .width(140.)
                        .height(crate::dimensions::HEIGHT_SMALL)
                        .options(vec![
                            MinecraftSelectOption::new("gl", "OpenGL"),
                            MinecraftSelectOption::new("vk", "Vulkan"),
                        ])
                        .default_value(Some("gl".into()));
                });
            ui.column()
                .padding(inset)
                .grouped(inset.left)
                .gap(4.)
                .content(|ui| {
                    let current = distance.clone();
                    ui.text(minecraftui::Binding::derive(move || {
                        if zh {
                            format!("渲染距离   {} 区块", current.get())
                        } else {
                            format!("Render distance   {} chunks", current.get())
                        }
                    }))
                    .wrap(true);
                    ui.slider().range(2.0..=32.0).step(2.).bind_value(&distance);
                });
            crate::settings::switch_item(
                ui,
                if zh { "全屏显示" } else { "Fullscreen" },
                None,
                &fullscreen,
                false,
                |_| {},
            );
        });
}
