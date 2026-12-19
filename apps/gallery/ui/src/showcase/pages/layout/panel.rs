//! 面板的固定区域、自定义插槽和相邻边框示例。

use minecraftui::{MinecraftButtonStyle, Signal, Ui};

use super::example_support::{DemoAction, action_result, demo_heading, demo_width};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::page::text_lines;

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftPanel",
    group: Group::Layout,
    icon: "blocks",
    supports_disabling: false,
    render: panel,
    properties: &[
        "title",
        "subtitle",
        "header",
        "actions",
        "content",
        "footer",
        "body_height",
        "actions_width",
        "gap",
    ],
    events: &[],
    dsl: r#"
ui.column("summary").gap(0.0).content(|ui| {
    ui.minecraft_panel("mode")
        .content(|ui| { ui.minecraft_text("value").text("Survival"); });
    ui.minecraft_panel("difficulty")
        .content(|ui| { ui.minecraft_text("value").text("Normal"); });
});

// 面板贴合其他区域时也保留独立边框。
ui.minecraft_panel("settings")
    .border_collapse(BorderCollapse::Separate)
    .title("World settings")
    .subtitle("Local world")
    .content(|ui| { ui.minecraft_text("seed").text("Seed: 42"); });
"#,
};

fn panel(ui: &mut Ui, preview: &Preview) {
    let width = demo_width(preview).min(560.0);
    let action = Signal::new(None);
    demo_heading(ui, preview, "panel_fixed_regions");
    world_settings_panel(ui, preview, width, &action);
    demo_heading(ui, preview, "panel_custom_regions");
    resource_workspace_panel(ui, preview, width, &action);
    action_result(ui, preview, action);
    demo_heading(ui, preview, "panel_shared_border");
    // 紧贴的面板默认共用一条横边，间距由外层列控制。
    ui.column("summary").width(width).gap(0.0).content(|ui| {
        for key in ["panel_game_mode", "panel_difficulty"] {
            let label = preview.text(key);
            ui.minecraft_panel(key).content(move |ui| {
                ui.minecraft_text("value").text(label.clone()).wrap(true);
            });
        }
    });
}

fn world_settings_panel(ui: &mut Ui, preview: &Preview, width: f32, action: &DemoAction) {
    let content = preview.clone();
    let panel = ui
        .minecraft_panel("world_settings")
        .width(width)
        .actions_width(68.0)
        .actions(panel_actions(
            preview,
            action,
            &[("panel_reload", MinecraftButtonStyle::Gray)],
        ))
        .body_height(super::example_support::demo_height(preview))
        .gap(8.0)
        .content(move |ui| {
            // 正文的高度受限，滚动时标题和保存按钮留在视口外。
            for key in [
                "panel_game_mode",
                "panel_difficulty",
                "panel_world_type",
                "panel_coordinates",
                "panel_friendly_fire",
                "panel_spawn_radius",
            ] {
                let label = content.text(key);
                ui.minecraft_app(key)
                    .background(0xff48494a)
                    .padding(7.0)
                    .content(move |ui| {
                        text_lines(ui, &label.get(), (width - 70.0).max(1.0), 14.0, false);
                    });
            }
        })
        .footer(panel_actions(
            preview,
            action,
            &[("panel_save", MinecraftButtonStyle::Green)],
        ));
    if width >= 320.0 {
        panel
            .title(preview.text("panel_world_title"))
            .subtitle(preview.text("panel_world_subtitle"));
    } else {
        let header = preview.clone();
        panel.header(move |ui| {
            panel_heading(
                ui,
                &header,
                width,
                "panel_world_title",
                "panel_world_subtitle",
            );
        });
    }
}

fn resource_workspace_panel(ui: &mut Ui, preview: &Preview, width: f32, action: &DemoAction) {
    let (header, content) = (preview.clone(), preview.clone());
    ui.minecraft_panel("resource_workspace")
        .width(width)
        .header(move |ui| {
            panel_heading(
                ui,
                &header,
                width,
                "panel_workspace_title",
                "panel_workspace_subtitle",
            );
        })
        .actions_width(68.0)
        .actions(panel_actions(
            preview,
            action,
            &[("panel_refresh", MinecraftButtonStyle::Gray)],
        ))
        .content(move |ui| {
            text_lines(
                ui,
                &content.text("panel_workspace_body").get(),
                (width - 32.0).max(1.0),
                14.0,
                false,
            );
        })
        .footer(panel_actions(
            preview,
            action,
            &[
                ("cancel", MinecraftButtonStyle::Gray),
                ("panel_apply", MinecraftButtonStyle::Green),
            ],
        ));
}

fn panel_heading(
    ui: &mut Ui,
    preview: &Preview,
    width: f32,
    title: &'static str,
    subtitle: &'static str,
) {
    let label_width = (width - 108.0).max(1.0);
    ui.column("heading").gap(0.0).content(|ui| {
        text_lines(ui, &preview.text(title).get(), label_width, 18.0, false);
    });
    ui.column("subtitle").gap(0.0).content(|ui| {
        text_lines(ui, &preview.text(subtitle).get(), label_width, 13.0, false);
    });
}

fn panel_actions(
    preview: &Preview,
    action: &DemoAction,
    buttons: &'static [(&'static str, MinecraftButtonStyle)],
) -> impl Fn(&mut Ui) + 'static {
    let preview = preview.clone();
    let action = action.clone();
    move |ui| {
        for &(key, style) in buttons {
            let action = action.clone();
            ui.minecraft_button(key)
                .text(preview.text(key))
                .height(32.0)
                .font_size(13.0)
                .padding(minecraftui::Insets::new(4.0, 0.0, 4.0, 0.0))
                .style(style)
                .disabled(preview.disabled())
                .on_activate(move |_| {
                    action.set(Some(key));
                });
        }
    }
}
