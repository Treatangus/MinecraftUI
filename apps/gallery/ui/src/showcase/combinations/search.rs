/*! 示例目录只提供数据，查询逻辑由搜索视图封装。 */
use crate::views::search::pack_search;
use minecraftui::{Density, Ui};

/** 向可复用的搜索框传入资源包名称和安装状态。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let packs = &[("Forest", true), ("Ocean", false), ("Mountain", true)];
    pack_search(ui, zh, density, packs);
}
