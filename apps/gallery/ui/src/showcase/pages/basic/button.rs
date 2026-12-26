/*! 按钮的基础用法、尺寸、图标、提示和配色。 */

use minecraftui::{MinecraftButtonVariant, MinecraftSpinnerColor, MinecraftTooltipPlacement, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftButton",
    group: Group::Basic,
    icon: "cursor-fill",
    supports_disabling: true,
    render,
    properties: &[
        "text",
        "icon",
        "icon_size",
        "color",
        "size",
        "font_size",
        "disabled",
        "content",
        "variant",
        "trailing_icon",
        "icon_gap",
        "loading",
        "loading_text",
        "repeat",
        "text_align",
        "icon_color",
        "text_color",
    ],
    events: &["on_activate(FnMut(InputSource))"],
    example: sample!(basic::button),
};

pub(in crate::showcase) const ICON_BUTTON: ComponentPage = ComponentPage {
    name: "MinecraftIconButton",
    group: Group::Basic,
    icon: "settings",
    supports_disabling: true,
    properties: &[
        "icon",
        "icon_size",
        "variant",
        "color",
        "icon_color",
        "size",
        "disabled",
        "repeat",
        "loading",
        "accessibility_label",
    ],
    events: &["on_activate(FnMut(InputSource))"],
    render: icon_button,
    example: sample!(basic::icon_button),
};

fn icon_button(ui: &mut Ui, preview: &Preview) {
    ui.row().gap(8.0).wrap(true).content(|ui| {
        for (id, icon, name, variant) in [
            (
                "primary",
                "save",
                "button_save",
                MinecraftButtonVariant::Primary,
            ),
            (
                "secondary",
                "settings",
                "settings_title",
                MinecraftButtonVariant::Secondary,
            ),
            (
                "outlined",
                "save",
                "button_save",
                MinecraftButtonVariant::Outlined,
            ),
            (
                "text",
                "settings",
                "settings_title",
                MinecraftButtonVariant::Text,
            ),
            (
                "danger",
                "delete",
                "button_delete",
                MinecraftButtonVariant::Danger,
            ),
        ] {
            ui.key(format!("icon_button:{}", id), |ui| {
                ui.icon_button()
                    .icon(icon)
                    .variant(variant)
                    .icon_size(20.0)
                    .accessibility_label(preview.text(name))
                    .disabled(preview.disabled());
            });
        }
    });
}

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
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("button_primary"))
            .variant(MinecraftButtonVariant::Primary)
            .disabled(preview.disabled());
        ui.button(preview.text("button_secondary"))
            .variant(MinecraftButtonVariant::Secondary)
            .disabled(preview.disabled());
    });
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("state_danger"))
            .variant(MinecraftButtonVariant::Danger)
            .disabled(preview.disabled());
        ui.button(preview.text("state_realms"))
            .variant(MinecraftButtonVariant::Realms)
            .disabled(preview.disabled());
    });
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("button_plain"))
            .variant(MinecraftButtonVariant::Text)
            .disabled(preview.disabled());
        ui.button(preview.text("state_disabled")).disabled(true);
    });
    loading(ui, preview);
}

fn loading(ui: &mut Ui, preview: &Preview) {
    /* 加载状态用内容区域组合指示器和文字，并暂停按钮交互。 */
    ui.button("")
        .width(crate::dimensions::WIDTH_MEDIUM)
        .disabled(true)
        .content(|ui| {
            ui.row().width(126.0).gap(8.0).content(|ui| {
                ui.spinner()
                    .size((22.0, 28.0))
                    .diameter(14.0)
                    .color(MinecraftSpinnerColor::Black)
                    .animated(true);
                ui.text(preview.text("button_loading"))
                    .height(28.0)
                    .font_size(crate::dimensions::FONT_LABEL)
                    .color(0xff48494a);
            });
        });
}

fn sizes(ui: &mut Ui, preview: &Preview) {
    let presets = [
        (
            "size_extra_small",
            crate::dimensions::SIZE_EXTRA_SMALL,
            crate::dimensions::FONT_CAPTION,
        ),
        (
            "size_small",
            crate::dimensions::SIZE_SMALL,
            crate::dimensions::FONT_LABEL,
        ),
        (
            "size_medium",
            crate::dimensions::SIZE_MEDIUM,
            crate::dimensions::FONT_LABEL,
        ),
        (
            "size_large",
            crate::dimensions::SIZE_LARGE,
            crate::dimensions::FONT_LABEL_LARGE,
        ),
    ];
    /* 窄视口每行放一个按钮，以便看清每档预设的宽高。 */
    let columns = if preview.example_width() >= 510.0 {
        2
    } else {
        1
    };
    for row in presets.chunks(columns) {
        ui.key(format!("row:{}", row[0].0), |ui| {
            ui.row().gap(8.0).content(|ui| {
                for &(label, size, font) in row {
                    ui.key(format!("button:{}", label), |ui| {
                        ui.button(preview.text(label))
                            .size(size)
                            .font_size(font)
                            .disabled(preview.disabled());
                    });
                }
            });
        });
    }
}

fn icons(ui: &mut Ui, preview: &Preview) {
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("button_save"))
            .icon("save")
            .variant(MinecraftButtonVariant::Primary)
            .disabled(preview.disabled());
        ui.button(preview.text("button_delete"))
            .icon("delete")
            .variant(MinecraftButtonVariant::Danger)
            .disabled(preview.disabled());
    });
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("confirm"))
            .size(crate::dimensions::SIZE_SMALL)
            .font_size(crate::dimensions::FONT_LABEL)
            .icon("enter")
            .disabled(preview.disabled());
        ui.button("")
            .width(54.0)
            .icon("plus")
            .icon_size(22.0)
            .variant(MinecraftButtonVariant::Primary)
            .disabled(preview.disabled());
    });
}

fn tooltip(ui: &mut Ui, preview: &Preview) {
    let text = preview.text("tooltip_target");
    let disabled = preview.disabled();
    ui.tooltip(preview.text("tooltip_hint"))
        .placement(MinecraftTooltipPlacement::Bottom)
        .disabled(disabled.clone())
        .trigger_content(move |ui| {
            ui.button(text.clone())
                .size(crate::dimensions::SIZE_MEDIUM)
                .variant(MinecraftButtonVariant::Primary)
                .disabled(disabled.clone());
        });
}

fn custom_colors(ui: &mut Ui, preview: &Preview) {
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("button_color_orange"))
            .color(0xffff6b35)
            .disabled(preview.disabled());
        ui.button(preview.text("button_color_purple"))
            .icon("star")
            .color(0xff8e44ad)
            .disabled(preview.disabled());
    });
    ui.row().gap(8.0).content(|ui| {
        ui.button(preview.text("button_color_green"))
            .color(0xff2ecc71)
            .disabled(preview.disabled());
        ui.button(preview.text("button_color_pink"))
            .color(0xffe84393)
            .disabled(preview.disabled());
    });
}

fn heading(ui: &mut Ui, preview: &Preview, label: &'static str) {
    ui.key(format!("text:{}", label), |ui| {
        ui.text(preview.text(label)).font_size(17.0);
    });
}
