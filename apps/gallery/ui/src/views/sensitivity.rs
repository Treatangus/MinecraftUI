/*! 同一个业务数值有拖动和直接输入两种编辑方式。 */
use minecraftui::{CrossAxisAlignment, IntField, MinecraftNumberInputLayout, Ui};

/** 数字始终贴近它的标题。调节滑块时无需到另一行寻找变化后的数值。 */
pub fn sensitivity(ui: &mut Ui, title: &str, amount: &IntField) {
    ui.column().gap(4.).content(|ui| {
        ui.row()
            .gap(8.)
            .align(CrossAxisAlignment::Center)
            .content(|ui| {
                ui.text(title.to_owned()).wrap(true);
                ui.number_input()
                    .width(104.)
                    .suffix("%")
                    .accessibility_label(title.to_owned())
                    .layout(MinecraftNumberInputLayout::Basic)
                    .bind_field(amount);
            });
        ui.slider()
            .height(42.)
            .frame(false)
            .tick_interval(50.)
            .accessibility_label(title.to_owned())
            .bind_field(amount);
    });
}
