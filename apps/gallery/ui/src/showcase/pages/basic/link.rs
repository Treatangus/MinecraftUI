/*! 链接的激活与禁用状态。 */

use minecraftui::{Binding, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 文字链接页的属性与激活事件。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLink",
    group: Group::Basic,
    icon: "external-link",
    supports_disabling: true,
    render: link,
    properties: &["text", "font_size", "disabled"],
    events: &["on_activate(FnMut(InputSource))"],
    example: sample!(basic::link),
};

/** 对比可激活和禁用状态的链接。 */
fn link(ui: &mut Ui, preview: &Preview) {
    let current = ui.state(false);
    let change = current.clone();
    ui.link(preview.text("scroll_two"))
        .disabled(preview.disabled())
        .on_activate(move |_| {
            change.set(!change.peek());
        });
    ui.link(preview.text("state_disabled")).disabled(true);
    let (first, second) = (preview.text("scroll_one"), preview.text("scroll_two"));
    ui.text(Binding::derive(move || {
        if current.get() {
            second.get()
        } else {
            first.get()
        }
    }));
}
