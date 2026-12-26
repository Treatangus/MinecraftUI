/*! 单独运行的应用入口。窗口系统只需负责提供边界、输入和绘制目标。 */
use minecraftui::prelude::*;

/** 每一行只有一个可访问的开关目标。内容排布和变更后的业务行为由调用方决定。 */
fn switch_row(
    ui: &mut Ui,
    title: &'static str,
    enabled: &Signal<bool>,
    on_change: impl FnMut(ValueChange<bool>) + 'static,
) {
    ui.row()
        .padding(10.)
        .gap(8.)
        .align(CrossAxisAlignment::Center)
        .accessibility_label(title)
        .bind_toggle(SemanticRole::Switch, enabled, on_change)
        .content(|ui| {
            ui.icon("world").size((20., 20.));
            ui.text(title).wrap(true);
            ui.switch().indicator(enabled);
        });
}

/** 示范宿主挂载、激活和恢复的最短完整流程，无需启动窗口。 */
fn main() {
    let mut app = Application::new(|ui| {
        let enabled = ui.saveable("settings/world_notifications", true);
        switch_row(ui, "World notifications", &enabled, |change| {
            println!(
                "{} → {} ({:?})",
                change.old_value, change.new_value, change.source
            );
        });
    });
    app.layout(Bounds {
        width: 360.,
        height: 240.,
        ..Bounds::default()
    });
    let target = app
        .scene()
        .semantics()
        .into_iter()
        .find(|node| node.role == SemanticRole::Switch)
        .unwrap();
    assert_eq!(target.checked, Some(true));
    assert!(app.scene_mut().activate_semantic(&target.path));
    app.tick(16);
    let state = UiState::restore(&app.snapshot());
    assert!(!state.signal("settings/world_notifications", true).get());
}
