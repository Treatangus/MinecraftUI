/*! 浮层与对话框的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 确认对话框的最小可运行示例。 */
pub fn confirm(ui: &mut Ui) {
    let open = ui.state(false);
    let trigger = open.clone();
    ui.button("Delete world").on_activate(move |_| {
        trigger.set(true);
    });
    ui.confirm()
        .bind_open(&open)
        .title("Delete world?")
        .confirm_text("Delete")
        .danger(true)
        .on_confirm(|| { /* Delete world */ });
}

/** 菜单的最小可运行示例。 */
pub fn menu(ui: &mut Ui) {
    let music = ui.state(true);
    ui.menu()
        .label("More actions")
        .icon_size(20.0)
        .items(vec![
            MinecraftMenuItem::header("Worlds"),
            MinecraftMenuItem::new("Open world")
                .icon("mc-world")
                .shortcut("Ctrl+O"),
            MinecraftMenuItem::divider(),
            MinecraftMenuItem::checkbox("Music", music).close_on_select(false),
            MinecraftMenuItem::new("Delete").danger(true),
        ])
        .close_on_content_click(true);
}

/** 浮层的最小可运行示例。 */
pub fn overlay(ui: &mut Ui) {
    let open = ui.state(false);
    let trigger = open.clone();
    ui.button("Preview").on_activate(move |_| {
        trigger.set(true);
    });
    ui.overlay()
        .bind_open(&open)
        .surface_size(320.0, 180.0)
        .modal(true)
        .content(|ui| {
            ui.text("World preview");
        });
}

/** 悬停提示的最小可运行示例。 */
pub fn tooltip(ui: &mut Ui) {
    ui.tooltip("Copy the world seed")
        .placement(MinecraftTooltipPlacement::Top)
        .delay(250)
        .long_press_delay(Some(500))
        .trigger_content(|ui| {
            ui.button("Copy");
        });
}
