/*! 两个版本分组复用同一个构造函数。 */
use crate::views::versions::version_group;
use minecraftui::{Density, MinecraftListDivider, Ui};

/** 按版本分组保存选项，列表重排不影响当前选择。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let forge = version_group(
        ui,
        zh,
        "forge",
        "Forge",
        &[
            ("68.0.1", "2026/12/18 21:09"),
            ("68.0.0", "2026/12/17 22:40"),
        ],
        true,
    )
    .leading_content(32., |ui| {
        ui.image(minecraftui::ImageSource::named("gallery:pack"))
            .size((32., 32.));
    });
    let fabric = version_group(
        ui,
        zh,
        "fabric",
        "Fabric",
        &[
            ("0.18.1", "2026/12/18 19:00"),
            ("0.18.0", "2026/12/17 10:30"),
        ],
        false,
    )
    .leading_icon("cube")
    .icon_size(32.);
    ui.list()
        .density(density)
        .divider(MinecraftListDivider::Full)
        .items(vec![forge, fabric]);
}
