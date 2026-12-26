/*! 组合示例中嵌套设置的调用方式。 */
use crate::views::advanced::particles;
use minecraftui::{Density, Ui};

/** 父级保存粒子开关，展开面板通过可见性保留内部数量。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let enabled = ui.state(true);
    particles(ui, zh, density, &enabled);
}
