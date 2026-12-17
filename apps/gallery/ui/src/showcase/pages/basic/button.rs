//! 按钮的基础用法、尺寸、图标、提示和配色。

use minecraftui::{
    MinecraftButtonStyle, MinecraftSpinnerColor, MinecraftTooltipPlacement, OreUiSize, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftButton",
    group: Group::Basic,
    icon: "cursor-fill",
    supports_disabling: true,
    render: render,
    properties: &[
        "text",
        "icon",
        "icon_size",
        "style",
        "color",
        "size",
        "font_size",
        "disabled",
        "content",
    ],
    events: &["on_activate(FnMut(InputSource))"],
    dsl: r#"
ui.minecraft_button("save")
    .text("Save")
    .icon("save")
    .icon_size(24.0)
    .style(MinecraftButtonStyle::Green);
"#,
};

fn render(ui: &mut Ui, preview: &Preview) {
    heading(ui, preview, "button_basic");
    basic(ui, preview);
    heading(ui, preview, "demo_sizes");
    sizes(ui, preview);
    heading(ui, preview, "button_icons");
    icons(ui, preview);
    heading(ui, preview, "button_tooltip");
    tooltip(ui, preview);
    heading(ui, preview, "button_custom_colors");
    custom_colors(ui, preview);
}

fn basic(ui: &mut Ui, preview: &Preview) {
    ui.row("basic_actions").gap(8.0).content(|ui| {
        ui.minecraft_button("primary")
            .text(preview.text("button_primary"))
            .style(MinecraftButtonStyle::Green)
            .disabled(preview.disabled());
        ui.minecraft_button("secondary")
            .text(preview.text("button_secondary"))
            .style(MinecraftButtonStyle::Gray)
            .disabled(preview.disabled());
    });
    ui.row("basic_colors").gap(8.0).content(|ui| {
        ui.minecraft_button("danger")
            .text(preview.text("state_danger"))
            .style(MinecraftButtonStyle::Red)
            .disabled(preview.disabled());
        ui.minecraft_button("realms")
            .text(preview.text("state_realms"))
            .style(MinecraftButtonStyle::Realms)
            .disabled(preview.disabled());
    });
    ui.row("plain_and_disabled").gap(8.0).content(|ui| {
        ui.minecraft_button("plain")
            .text(preview.text("button_plain"))
            .style(MinecraftButtonStyle::Plain)
            .disabled(preview.disabled());
        ui.minecraft_button("disabled")
            .text(preview.text("state_disabled"))
            .disabled(true);
    });
    loading(ui, preview);
}

fn loading(ui: &mut Ui, preview: &Preview) {
    // 加载状态用内容插槽组合指示器和文字，并暂停按钮交互。
    ui.minecraft_button("loading")
        .width(OreUiSize::Medium.control_width())
        .disabled(true)
        .content(|ui| {
            ui.row("indicator").width(126.0).gap(8.0).content(|ui| {
                ui.minecraft_spinner("spinner")
                    .size((22.0, 28.0))
                    .diameter(14.0)
                    .color(MinecraftSpinnerColor::Black)
                    .animated(true);
                ui.minecraft_text("label")
                    .height(28.0)
                    .text(preview.text("button_loading"))
                    .font_size(OreUiSize::Medium.font_size())
                    .color(0xff48494a);
            });
        });
}

fn sizes(ui: &mut Ui, preview: &Preview) {
    let presets = [
        ("size_extra_small", OreUiSize::ExtraSmall),
        ("size_small", OreUiSize::Small),
        ("size_medium", OreUiSize::Medium),
        ("size_large", OreUiSize::Large),
    ];
    // 窄视口每行放一个按钮，以便看清每档预设的宽高。
    let columns = if preview.example_width() >= 510.0 {
        2
    } else {
        1
    };
    for row in presets.chunks(columns) {
        ui.row(row[0].0).gap(8.0).content(|ui| {
            for &(label, size) in row {
                ui.minecraft_button(label)
                    .text(preview.text(label))
                    .size(size)
                    .font_size(size.font_size())
                    .disabled(preview.disabled());
            }
        });
    }
}

fn icons(ui: &mut Ui, preview: &Preview) {
    ui.row("icon_actions").gap(8.0).content(|ui| {
        ui.minecraft_button("save")
            .text(preview.text("button_save"))
            .icon("save")
            .style(MinecraftButtonStyle::Green)
            .disabled(preview.disabled());
        ui.minecraft_button("delete")
            .text(preview.text("button_delete"))
            .icon("delete")
            .style(MinecraftButtonStyle::Red)
            .disabled(preview.disabled());
    });
    ui.row("icon_confirm_add").gap(8.0).content(|ui| {
        ui.minecraft_button("confirm")
            .size(OreUiSize::Small)
            .font_size(OreUiSize::Small.font_size())
            .text(preview.text("confirm"))
            .icon("enter")
            .disabled(preview.disabled());
        ui.minecraft_button("add")
            .width(54.0)
            .icon("plus")
            .icon_size(22.0)
            .style(MinecraftButtonStyle::Green)
            .disabled(preview.disabled());
    });
}

fn tooltip(ui: &mut Ui, preview: &Preview) {
    let text = preview.text("tooltip_target");
    let disabled = preview.disabled();
    ui.minecraft_tooltip("button_with_tooltip", preview.text("tooltip_hint"))
        .placement(MinecraftTooltipPlacement::Bottom)
        .disabled(disabled.clone())
        .trigger_content(move |ui| {
            ui.minecraft_button("target")
                .size(OreUiSize::Medium)
                .text(text.clone())
                .style(MinecraftButtonStyle::Green)
                .disabled(disabled.clone());
        });
}

fn custom_colors(ui: &mut Ui, preview: &Preview) {
    ui.row("orange_and_purple").gap(8.0).content(|ui| {
        ui.minecraft_button("orange")
            .text(preview.text("button_color_orange"))
            .color(0xffff6b35)
            .disabled(preview.disabled());
        ui.minecraft_button("purple")
            .text(preview.text("button_color_purple"))
            .icon("star")
            .color(0xff8e44ad)
            .disabled(preview.disabled());
    });
    ui.row("green_and_pink").gap(8.0).content(|ui| {
        ui.minecraft_button("green")
            .text(preview.text("button_color_green"))
            .color(0xff2ecc71)
            .disabled(preview.disabled());
        ui.minecraft_button("pink")
            .text(preview.text("button_color_pink"))
            .color(0xffe84393)
            .disabled(preview.disabled());
    });
}

fn heading(ui: &mut Ui, preview: &Preview, label: &'static str) {
    ui.minecraft_text(label)
        .text(preview.text(label))
        .font_size(17.0);
}
