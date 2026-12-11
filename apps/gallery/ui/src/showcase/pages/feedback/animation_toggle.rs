//! 控制演示动画的共用按钮。

use minecraftui::{Binding, Signal, Ui};

use crate::showcase::Preview;

pub(in crate::showcase) fn animation_toggle(ui: &mut Ui, preview: &Preview) -> Binding<bool> {
    let active = Signal::new(false);
    let toggle = active.clone();
    ui.minecraft_button("animate")
        .text(preview.text("toggle_animation"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            toggle.set(!toggle.peek());
        });
    Binding::derive(move || active.get())
}
