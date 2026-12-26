/*! 反馈的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 提示条的最小可运行示例。 */
pub fn alert(ui: &mut Ui) {
    ui.alert("Save a copy before changing the world.")
        .title("Backup required")
        .density(Density::Compact)
        .leading_icon("warning")
        .variant(MinecraftAlertVariant::Warning)
        .closable(true);
}

/** 加载遮罩的最小可运行示例。 */
pub fn loading_mask(ui: &mut Ui) {
    let loading = ui.state(true);
    ui.loading_mask()
        .bind_open(&loading)
        .text("Loading world")
        .scrim_opacity(0.85)
        .animated(true);
}

/** 通知宿主的最小可运行示例。 */
pub fn pop_host(ui: &mut Ui) {
    let queue = MinecraftPopQueue::default();
    ui.pop_host(queue.clone())
        .surface_width(300.0)
        .max_visible(3)
        .duplicate_policy(MinecraftDuplicatePolicy::Merge);
    queue.show("World saved", 2200, MinecraftSnackbarVariant::Success);
}

/** 进度条的最小可运行示例。 */
pub fn progress(ui: &mut Ui) {
    ui.progress()
        .label("Loading world")
        .value(64.0)
        .range(0.0..=100.0)
        .track_height(18.0)
        .value_format(|value| format!("{value:.0}%"))
        .show_value(true);

    ui.progress()
        .style(MinecraftProgressStyle::Minimal)
        .color(0xff2e6be5)
        .indeterminate(true)
        .show_value(false);
}

/** 骨架屏的最小可运行示例。 */
pub fn skeleton(ui: &mut Ui) {
    ui.skeleton().height(34.0);
    ui.skeleton().width(210.0).height(18.0);
}

/** 临时消息条的最小可运行示例。 */
pub fn snackbar(ui: &mut Ui) {
    ui.snackbar("World saved")
        .variant(MinecraftSnackbarVariant::Success)
        .closable(true)
        .timeout(3000)
        .action("Undo", || { /* Undo change */ });
}

/** 加载指示器的最小可运行示例。 */
pub fn spinner(ui: &mut Ui) {
    ui.spinner()
        .diameter(48.0)
        .speed(1.25)
        .color(MinecraftSpinnerColor::Black)
        .animated(true);
}
