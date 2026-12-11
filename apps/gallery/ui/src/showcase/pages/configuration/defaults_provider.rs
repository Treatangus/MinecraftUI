//! 控件默认属性继承和覆盖的示例。

use minecraftui::{
    MinecraftButton, MinecraftButtonDefaults, MinecraftButtonStyle, MinecraftDefaults, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDefaultsProvider",
    group: Group::Configuration,
    icon: "settings",
    supports_disabling: false,
    render: defaults_provider,
    properties: &["defaults", "content", "MinecraftDefaults::with"],
    events: &[],
    dsl: r#"
let defaults = MinecraftDefaults::default()
    .with::<MinecraftButton, _>(MinecraftButtonDefaults {
        style: Some(MinecraftButtonStyle::Realms),
        font_size: Some(18.0),
    });
ui.minecraft_defaults_provider("defaults").defaults(defaults)
    .content(|ui| { ui.minecraft_button("play").text("Play"); });
"#,
};

fn defaults_provider(ui: &mut Ui, preview: &Preview) {
    let preview = preview.clone();
    let defaults =
        MinecraftDefaults::default().with::<MinecraftButton, _>(MinecraftButtonDefaults {
            style: Some(MinecraftButtonStyle::Realms),
            font_size: Some(18.0),
        });
    ui.minecraft_defaults_provider("defaults")
        .defaults(defaults)
        .content(move |ui| {
            ui.minecraft_button("inherited")
                .text(preview.text("state_inherited"))
                .disabled(preview.disabled());
            ui.minecraft_button("override")
                .text(preview.text("state_override"))
                .style(MinecraftButtonStyle::Green)
                .disabled(preview.disabled());
        });
}
