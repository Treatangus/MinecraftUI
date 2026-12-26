/*! 用查询词和安装状态共同筛选资源包。 */
use minecraftui::{Density, MinecraftListItem, Ui};

/** 查询与筛选共同决定数据集，空结果保留输入框和筛选状态。 */
pub fn pack_search(
    ui: &mut Ui,
    zh: bool,
    density: Density,
    packs: &'static [(&'static str, bool)],
) {
    let query = ui.state(String::new());
    let installed = ui.state(false);
    ui.text_field()
        .leading_icon("mc-magnifying-glass")
        .clearable(true)
        .placeholder(if zh {
            "搜索资源包"
        } else {
            "Search resource packs"
        })
        .bind_text(&query);
    ui.checkbox()
        .text(if zh {
            "仅显示已安装"
        } else {
            "Installed only"
        })
        .bind_checked(&installed);
    ui.view(move |ui| {
        let needle = query.get().trim().to_lowercase();
        let only = installed.get();
        let items: Vec<_> = packs
            .iter()
            .copied()
            .filter(|(name, active)| (!only || *active) && name.to_lowercase().contains(&needle))
            .map(|(name, active)| {
                MinecraftListItem::new(name, name)
                    .leading_icon("cube")
                    .description(match (zh, active) {
                        (true, true) => "已安装",
                        (true, false) => "可下载",
                        (false, true) => "Installed",
                        (false, false) => "Available",
                    })
            })
            .collect();
        let count = items.len();
        ui.text(if zh {
            format!("匹配 {count} 个资源包")
        } else {
            format!("{count} matching packs")
        })
        .font_size(14.)
        .color(0xffa5df87);
        if items.is_empty() {
            ui.text(if zh {
                "没有匹配的资源包"
            } else {
                "No matching packs"
            });
        } else {
            ui.list().density(density).items(items);
        }
    });
}
