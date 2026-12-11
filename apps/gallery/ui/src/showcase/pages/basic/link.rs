//! 链接的激活与禁用状态。

use minecraftui::{Binding, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLink",
    group: Group::Basic,
    icon: "external-link",
    supports_disabling: true,
    render: link,
    properties: &["text", "font_size", "disabled"],
    events: &["on_click(FnMut())"],
    dsl: r#"
ui.minecraft_link("help")
    .text("Help")
    .on_click(|| { /* Open help */ });
"#,
};

fn link(ui: &mut Ui, preview: &Preview) {
    let current = Signal::new(false);
    let change = current.clone();
    ui.minecraft_link("activate")
        .text(preview.text("scroll_two"))
        .disabled(preview.disabled())
        .on_click(move || {
            change.set(!change.peek());
        });
    ui.minecraft_link("disabled")
        .text(preview.text("state_disabled"))
        .disabled(true);
    let (first, second) = (preview.text("scroll_one"), preview.text("scroll_two"));
    ui.minecraft_text("result").text(Binding::derive(move || {
        if current.get() {
            second.get()
        } else {
            first.get()
        }
    }));
}
