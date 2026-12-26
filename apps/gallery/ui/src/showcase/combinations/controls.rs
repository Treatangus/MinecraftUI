/*! 页面只传入标题和数值，复用同一组输入约束。 */
use crate::views::sensitivity::sensitivity;
use minecraftui::{Density, IntField, Ui};

/** 两个独立的灵敏度值分别绑定一组滑块和数字框。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let mouse = ui.remember(|| IntField::new(0..=200, 5, 100));
    let camera = ui.remember(|| IntField::new(0..=200, 5, 65));
    ui.provide(density, |ui| {
        let inset = crate::settings::padding(ui);
        ui.column().gap(12.).padding(inset).content(|ui| {
            sensitivity(ui, if zh { "鼠标灵敏度" } else { "Mouse" }, &mouse);
            ui.divider();
            sensitivity(ui, if zh { "视角灵敏度" } else { "Camera" }, &camera);
        });
    });
}
