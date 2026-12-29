/*! 基础控件的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 按钮的最小可运行示例。 */
pub fn button(ui: &mut Ui) {
    ui.button("Save")
        .icon("save")
        .icon_size(24.0)
        .variant(MinecraftButtonVariant::Primary);
}

/** 图标按钮的最小可运行示例。 */
pub fn icon_button(ui: &mut Ui) {
    ui.icon_button()
        .icon("save")
        .variant(MinecraftButtonVariant::Outlined)
        .accessibility_label("Save")
        .on_activate(|_| {});
}

/** 分隔线的最小可运行示例。 */
pub fn divider(ui: &mut Ui) {
    ui.divider().decorative(true).color(0xff737476);
}

/** 格式文本的最小可运行示例。 */
pub fn formatted_text(ui: &mut Ui) {
    ui.formatted_text("§aSurvival §lEnabled")
        .edition(MinecraftFormatEdition::Bedrock)
        .reduced_motion(true);
}

/** 图标的最小可运行示例。 */
pub fn icon(ui: &mut Ui) {
    ui.icon("mc-check-white").icon_size(20.0).color(0xff90e568);
    ui.svg_icon("M12 2L2 22h20L12 2Z")
        .pixel_size(8)
        .icon_size(48.0);
}

/** 图标选中动画的最小可运行示例。 */
pub fn icon_frame(ui: &mut Ui) {
    let selected = ui.state(false);
    let active = selected.clone();
    ui.icon_frame("mc-x-ui-menu-worlds-tab")
        .icon_size(40.0)
        .size((48.0, 48.0))
        .selected(Binding::derive(move || active.get()));
    ui.button("Switch selection").on_activate(move |_| {
        selected.set(!selected.get());
    });
}

/** 链接的最小可运行示例。 */
pub fn link(ui: &mut Ui) {
    ui.link("Help").on_activate(|_| { /* 打开帮助页。 */ });
}

/** 演示滑块分段、两种数值共享方式和纵向布局。 */
pub fn slider(ui: &mut Ui) {
    let distance = ui.state(50.0);
    ui.slider()
        .range(0.0..=100.0)
        .segments(4)
        .bind_value(distance);
    /* 普通信号只共享数值。滑块对齐到 5 的倍数，输入框允许逐一调整。 */
    let level = ui.state(83.0);
    ui.slider()
        .range(0.0..=100.0)
        .step(5.0)
        .tick_interval(25.0)
        .show_tick_labels(true)
        .bind_value(&level);
    ui.number_input()
        .min(0.0)
        .max(100.0)
        .step(1.0)
        .suffix("%")
        .bind_value(level);
    /* 需要共享整数刻度时显式绑定同一字段。提交 83 会吸附至 85。 */
    let volume = ui.remember(|| IntField::new(0..=100, 5, 85));
    ui.slider().bind_field(&volume);
    ui.number_input().bind_field(&volume);
    ui.slider()
        .size((56.0, 180.0))
        .vertical(true)
        .color(0xff2e6be5);
}

/** 开关的最小可运行示例。 */
pub fn switch(ui: &mut Ui) {
    let sounds = ui.state(true);
    ui.switch()
        .text("Sound effects")
        .checked_icon("mc-check-white")
        .unchecked_icon("mc-cross-white")
        .bind_checked(sounds);
}

/** 文本的最小可运行示例。 */
pub fn text(ui: &mut Ui) {
    ui.text("World settings").font_size(22.0).color(0xffffffff);
}
