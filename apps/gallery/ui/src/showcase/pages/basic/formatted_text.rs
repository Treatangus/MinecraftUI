/*! 基岩版和 Java 版格式化文本示例。 */

use minecraftui::{MinecraftFormatEdition, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

/** 格式化文本页的接口清单。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftFormattedText",
    group: Group::Basic,
    icon: "palette",
    supports_disabling: false,
    render: formatted_text,
    properties: &["text", "edition", "font_size", "color", "reduced_motion"],
    events: &[],
    example: sample!(basic::formatted_text),
};

/** 对比基岩版和 Java 版的文本格式代码。 */
fn formatted_text(ui: &mut Ui, _: &Preview) {
    ui.formatted_text("§lBedrock§r\n§aSwitch §bButton §eSlider")
        .edition(MinecraftFormatEdition::Bedrock);
    ui.formatted_text("§lJava§r\n§lBold §r§oItalic §r§nUnderline")
        .edition(MinecraftFormatEdition::Java);
    ui.formatted_text("§aSignal§r::new(0)");
    ui.formatted_text("§aui§r.button(§e\"example\"§r)\n    .text(§e\"MinecraftUI\"§r);")
        .font_size(15.0);
}
