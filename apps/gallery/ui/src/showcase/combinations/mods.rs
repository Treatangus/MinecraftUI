/*! 将两个模组交给同一个可复用的操作行。 */
use crate::views::mods::mod_row;
use minecraftui::{Density, Ui};

/** 两个模组独立保存启用状态，菜单操作只影响所在行。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let forest = ui.state(true);
    let ocean = ui.state(false);
    mod_row(ui, zh, density, "Forest Paths", "1.4.2", &forest);
    ui.divider();
    mod_row(ui, zh, density, "Ocean Sky", "2.0.0", &ocean);
}
