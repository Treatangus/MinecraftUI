/*! 布局、面板和卡片示例共用的标题、换行和动作反馈。 */

use minecraftui::{Binding, Signal, Ui};

use crate::locales::messages;
use crate::showcase::Preview;
use crate::showcase::page::next_line;

/** 当前示例最后一次触发的业务动作名。 */
pub(in crate::showcase::pages) type DemoAction = Signal<Option<&'static str>>;

/** 根据视口宽度计算示例的可用宽度。 */
pub(in crate::showcase::pages) fn demo_width(preview: &Preview) -> f32 {
    (preview.example_width() - 30.0).max(1.0)
}

/** 示例保留可见的上下文，横屏时仍能放下完整的操作行。 */
pub(in crate::showcase::pages) fn demo_height(preview: &Preview) -> f32 {
    (preview.viewport_size.get().1 * 0.52).clamp(280.0, 380.0)
}

/** 绘制示例分组标题。 */
pub(in crate::showcase::pages) fn demo_heading(ui: &mut Ui, preview: &Preview, key: &'static str) {
    ui.key(format!("text:{}", key), |ui| {
        ui.text(preview.text(key)).font_size(17.0);
    });
}

/** 显示示例按钮最近一次操作的结果。 */
pub(in crate::showcase::pages) fn action_result(
    ui: &mut Ui,
    preview: &Preview,
    action: DemoAction,
) {
    let locale = preview.locale.clone();
    ui.text(Binding::derive(move || {
        let locale = locale.get();
        action.get().map_or_else(String::new, |key| {
            let label = messages().message(locale, key);
            messages().format(locale, "demo_last_action", &[("action", label)])
        })
    }));
}

/** 按可用宽度显示可折行的标签。 */
pub(in crate::showcase::pages) fn wrapped_label(
    text: Binding<String>,
    width: f32,
    size: f32,
) -> Binding<String> {
    Binding::derive(move || {
        let text = text.get();
        let mut lines = Vec::new();
        for mut rest in text.lines() {
            loop {
                let (line, next) = next_line(rest, width.max(size), size);
                lines.push(line);
                if next.is_empty() {
                    break;
                }
                rest = next.trim_start();
            }
        }
        lines.join("\n")
    })
}
