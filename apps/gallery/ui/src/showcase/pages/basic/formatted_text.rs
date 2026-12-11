//! 基岩版和 Java 版格式化文本示例。

use minecraftui::{MinecraftFormatEdition, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftFormattedText",
    group: Group::Basic,
    icon: "palette",
    supports_disabling: false,
    render: formatted_text,
    properties: &["text", "edition", "font_size", "color", "reduced_motion"],
    events: &[],
    dsl: r#"
ui.minecraft_formatted_text("mode")
    .text("§aSurvival §lEnabled")
    .edition(MinecraftFormatEdition::Bedrock)
    .reduced_motion(true);
"#,
};

fn formatted_text(ui: &mut Ui, _: &Preview) {
    ui.minecraft_formatted_text("bedrock")
        .edition(MinecraftFormatEdition::Bedrock)
        .text("§lBedrock§r\n§aSwitch §bButton §eSlider");
    ui.minecraft_formatted_text("java")
        .edition(MinecraftFormatEdition::Java)
        .text("§lJava§r\n§lBold §r§oItalic §r§nUnderline");
    ui.minecraft_formatted_text("inline_code")
        .text("§aSignal§r::new(0)");
    ui.minecraft_formatted_text("dsl_code")
        .font_size(15.0)
        .text("§aui§r.minecraft_button(§e\"example\"§r)\n    .text(§e\"MinecraftUI\"§r);");
}
