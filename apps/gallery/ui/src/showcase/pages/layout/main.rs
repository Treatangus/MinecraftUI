/*! 主内容区的边距和滚动示例。 */

use minecraftui::{MinecraftLayoutOffsets, MinecraftScrollbarPlacement, Ui};

use super::example_support::demo_height;
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 主内容区页的边距和滚动配置。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftMain",
    group: Group::Layout,
    icon: "square",
    supports_disabling: false,
    render: main_content,
    properties: &[
        "offsets",
        "gap",
        "scroll_height",
        "scrollbar_placement",
        "bind_scroll_offset",
        "content",
    ],
    events: &[],
    example: sample!(layout::main),
};

/** 演示带边距的可滚动主体内容。 */
fn main_content(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.main()
        .height(demo_height(preview))
        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
        .offsets(MinecraftLayoutOffsets {
            start: 12.0,
            end: 12.0,
            ..Default::default()
        })
        .gap(8.0)
        .content(move |ui| {
            for key in [
                "scroll_one",
                "scroll_two",
                "scroll_three",
                "scroll_four",
                "scroll_five",
                "scroll_six",
                "scroll_seven",
                "scroll_eight",
            ] {
                ui.key(key, |ui| {
                    crate::settings::information(
                        ui,
                        content.text(key),
                        content.text("layout_region_details"),
                    );
                });
            }
        });
}
