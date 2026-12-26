/*! 在页面中创建可复用的显示设置分区。 */
use crate::views::rendering::display_settings;
use minecraftui::{Density, Ui};

/** 页面保存全屏开关，显示分区自行管理局部参数。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let fullscreen = ui.state(false);
    display_settings(ui, zh, density, &fullscreen);
}
