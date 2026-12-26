/*! 组合示例中单个下载任务的调用方式。 */
use crate::views::downloads::download_item;
use minecraftui::{Density, Ui};

/** 以本地进度模拟下载，暂停后禁止继续增加进度。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let progress = ui.state(45.0_f32);
    download_item(ui, zh, density, "Forest Paths.zip", &progress);
}
