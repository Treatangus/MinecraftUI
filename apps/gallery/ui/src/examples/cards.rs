/*! 卡片的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 卡片的最小可运行示例。 */
pub fn card(ui: &mut Ui) {
    ui.card()
        .variant(MinecraftCardVariant::Outlined)
        .content(|ui| {
            ui.card_item()
                .title_text("Realm save")
                .description("Last played today at 18:40")
                .leading_content(|ui| {
                    ui.icon("mc-star");
                });
            ui.card_text().text("Experimental gameplay");
            ui.card_actions().content(|ui| {
                ui.button("Enter");
            });
        });
    ui.card()
        .href("https://example.com")
        .title_text("Link card")
        .on_navigate(|target| println!("{target}"));
}

/** 卡片条目的最小可运行示例。 */
pub fn card_item(ui: &mut Ui) {
    ui.card_item()
        .title_text("Forest")
        .description("Survival")
        .leading_content(|ui| {
            ui.icon_from_set(MinecraftIconSet::Normal, "world");
        });
}

/** 卡片标题的最小可运行示例。 */
pub fn card_title(ui: &mut Ui) {
    ui.card_title().text("Forest world").font_size(20.0);
}

/** 卡片副标题的最小可运行示例。 */
pub fn card_subtitle(ui: &mut Ui) {
    ui.card_subtitle().text("Survival").font_size(13.0);
}

/** 卡片正文的最小可运行示例。 */
pub fn card_text(ui: &mut Ui) {
    ui.card_text().text("Seed: 42").leading(true);
}

/** 卡片操作区的最小可运行示例。 */
pub fn card_actions(ui: &mut Ui) {
    ui.card_actions().content(|ui| {
        ui.button("Play");
        ui.button("Edit");
    });
}
