/*! 控制演示动画的共用按钮。 */

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;

/** 提供启停当前示例动画的开关。 */
pub(in crate::showcase) fn animation_toggle(ui: &mut Ui, preview: &Preview) -> Binding<bool> {
    let active = ui.state(false);
    let toggle = active.clone();
    ui.button(preview.text("toggle_animation"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            toggle.set(!toggle.peek());
        });
    Binding::derive(move || active.get())
}
