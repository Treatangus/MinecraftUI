/*! 交互、静态与禁用列表项。 */

use minecraftui::{Binding, MinecraftIconSet, MinecraftListStyle, MinecraftProgressStyle, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 独立列表项页的内容与行为配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftListItem",
    group: Group::Navigation,
    icon: "object",
    supports_disabling: true,
    render: list_item,
    properties: &[
        "density",
        "title",
        "style",
        "font_size",
        "compact",
        "description",
        "leading_icon",
        "icon_size",
        "trailing_icon",
        "leading_content",
        "content",
        "trailing_content",
        "footer_content",
        "expanded_content",
        "default_expanded",
        "bind_expanded",
        "interactive",
        "disabled",
        "icon",
        "icon_right",
    ],
    events: &["on_activate(FnMut(InputSource))"],
    example: sample!(navigation::list_item),
};

/** 比较可交互、静态和禁用的列表项。 */
fn list_item(ui: &mut Ui, preview: &Preview) {
    let active = ui.state(false);
    let enabled = ui.state(true);
    let disabled = preview.disabled();
    ui.list_item("music")
        .title(preview.text("settings_music"))
        .description(preview.text("settings_music_desc"))
        .icon(MinecraftIconSet::Color, "sound-block")
        .disabled(disabled.clone())
        .trailing_content(76.0, move |ui| {
            ui.switch()
                .frame(false)
                .bind_checked(&enabled)
                .disabled(disabled.clone());
        });
    let selected = active.clone();
    ui.list_item("plains")
        .title(preview.text("scroll_one"))
        .description(preview.text("table_caption"))
        .style(MinecraftListStyle::Raised)
        .leading_icon("world")
        .trailing_icon("chevron-right")
        .icon_size(28.0)
        .disabled(preview.disabled())
        .on_activate(move |_| {
            selected.set(!selected.peek());
        });
    let (first, second) = (preview.text("scroll_two"), preview.text("scroll_three"));
    ui.list_item("terrain")
        .title(Binding::derive(move || {
            if active.get() {
                first.get()
            } else {
                second.get()
            }
        }))
        .interactive(false);
    let storage = preview.text("settings_storage");
    let usage = Binding::derive({
        let storage = storage.clone();
        move || format!("{}  64 / 100 MB", storage.get())
    });
    let disabled = preview.disabled();
    ui.list_item("storage")
        .title(storage)
        .icon(MinecraftIconSet::Color, "storage")
        .disabled(preview.disabled())
        .content(move |ui| {
            ui.text(usage.clone()).wrap(true).disabled(disabled.clone());
        })
        .footer_content(|ui| {
            ui.progress()
                .style(MinecraftProgressStyle::Minimal)
                .value(64.0)
                .show_value(false);
        })
        .interactive(false);
    ui.list_item("locked")
        .title(preview.text("state_disabled"))
        .leading_icon("locked")
        .disabled(true);
}
