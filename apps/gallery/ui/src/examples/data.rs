/*! 数据与媒体的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 头像的最小可运行示例。 */
pub fn avatar(ui: &mut Ui) {
    ui.avatar()
        .text("MC")
        .icon("players")
        .icon_size(32.0)
        .variant(MinecraftAvatarVariant::Outlined)
        .size(MinecraftAvatarSize::Large);
}

/** 徽标的最小可运行示例。 */
pub fn badge(ui: &mut Ui) {
    ui.badge().text("3").anchor("Invites").inline(true);
}

/** 标签块的最小可运行示例。 */
pub fn chip(ui: &mut Ui) {
    ui.chip("68.0.1").compact(true).display_only(true);
    ui.chip("Forest").selected(true).closable(true);
}

/** 数据表格的最小可运行示例。 */
pub fn data_table(ui: &mut Ui) {
    ui.data_table()
        .columns(vec![MinecraftDataColumn::new("name", "Item")])
        .rows(vec![MinecraftDataRow::new("oak").cell("name", "Oak")])
        .show_select(true);
}

/** 图片的最小可运行示例。 */
pub fn image(ui: &mut Ui) {
    ui.image(ImageSource::file("cover.webp"))
        .size((160.0, 96.0))
        .fit(ImageFit::Cover)
        .sampling(ImageSampling::Linear)
        .alt("Cover")
        .placeholder(|ui| {
            ui.text("…");
        })
        .fallback(|ui| {
            ui.text("—");
        });
}

/** 皮肤查看器的最小可运行示例。 */
pub fn skin_viewer(ui: &mut Ui) {
    let skin = MinecraftSkinTexture::sample();
    let transparent = ui.state(false);
    let checked = transparent.clone();
    ui.skin_viewer(skin)
        .scale(6.0)
        .pose(MinecraftSkinPose::None)
        .auto_rotate(false)
        .background(0xff252b37)
        .transparent_background(Binding::from_reader(move || checked.get()))
        .interactive(true);
    ui.checkbox().text("透明背景").bind_checked(transparent);
}

/** 表格的最小可运行示例。 */
pub fn table(ui: &mut Ui) {
    ui.table()
        .header_rows(vec![MinecraftTableRow::new(
            "head",
            vec![MinecraftTableCell::text("Biome")],
        )])
        .rows(vec![MinecraftTableRow::new(
            "forest",
            vec![MinecraftTableCell::text("Forest")],
        )])
        .striped(true);
}
