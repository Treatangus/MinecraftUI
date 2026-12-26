/*! 在页面中使用账户编辑表单。 */
use crate::views::profile::profile_editor;
use minecraftui::{Density, Ui};

/** 只有表单通过校验才更新已保存的名称。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let saved = ui.state("River".to_owned());
    profile_editor(ui, zh, density, &saved);
}
