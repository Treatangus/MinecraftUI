//! 主内容区的边距和滚动示例。

use minecraftui::{MinecraftLayoutOffsets, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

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
        "bind_scroll_offset",
        "content",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_main("viewport")
    .scroll_height(220.0)
    .gap(8.0)
    .content(|ui| { ui.minecraft_text("seed").text("World seed"); });
"#,
};

fn main_content(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    ui.minecraft_main("main")
        .height(155.0)
        .scroll_height(144.0)
        .offsets(MinecraftLayoutOffsets {
            start: 12.0,
            end: 8.0,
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
            ] {
                ui.minecraft_text(key).text(content.text(key)).height(25.0);
            }
        });
}
