/*! 面板的固定区域、自定义内容区域和相邻边框示例。 */

use minecraftui::{MinecraftButtonVariant, Ui};

use super::example_support::{DemoAction, action_result, demo_heading, demo_width};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::page::text_lines;

/** 面板页的布局与外框选项。 */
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
    example: sample!(layout::panel),
};

/** 展示固定区、自定义正文和相邻外框。 */
fn panel(ui: &mut Ui, preview: &Preview) {
    let width = demo_width(preview).min(560.0);
    let action = ui.state(None);
    demo_heading(ui, preview, "panel_fixed_regions");
    world_settings_panel(ui, preview, width, &action);
    demo_heading(ui, preview, "panel_custom_regions");
    resource_workspace_panel(ui, preview, width, &action);
    action_result(ui, preview, action);
    demo_heading(ui, preview, "panel_shared_border");
    /* 紧贴的面板默认共用一条横边，间距由外层列控制。 */
    ui.column().width(width).gap(0.0).content(|ui| {
        for key in ["panel_game_mode", "panel_difficulty"] {
            let label = preview.text(key);
            ui.key(format!("panel:{}", key), |ui| {
                ui.panel().content(move |ui| {
                    ui.text(label.clone()).wrap(true);
                });
            });
        }
    });
}

/** 将世界设置组合为独立面板。 */
fn world_settings_panel(ui: &mut Ui, preview: &Preview, width: f32, action: &DemoAction) {
    let content = preview.clone();
    let panel = ui
        .panel()
        .width(width)
        .actions_width(68.0)
        .actions(panel_actions(
            preview,
            action,
            &[("panel_reload", MinecraftButtonVariant::Secondary)],
        ))
        .body_height(super::example_support::demo_height(preview))
        .gap(8.0)
        .content(move |ui| {
            /* 正文的高度受限，滚动时标题和保存按钮留在视口外。 */
            for key in [
                "panel_game_mode",
                "panel_difficulty",
                "panel_world_type",
                "panel_coordinates",
                "panel_friendly_fire",
                "panel_spawn_radius",
            ] {
                let label = content.text(key);
                ui.key(format!("app:{}", key), |ui| {
                    ui.app()
                        .background(0xff48494a)
                        .padding(7.0)
                        .content(move |ui| {
                            text_lines(ui, &label.get(), (width - 70.0).max(1.0), 14.0, false);
                        });
                });
            }
        })
        .footer(panel_actions(
            preview,
            action,
            &[("panel_save", MinecraftButtonVariant::Primary)],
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

/** 构建带资源操作的工作区面板。 */
fn resource_workspace_panel(ui: &mut Ui, preview: &Preview, width: f32, action: &DemoAction) {
    let (header, content) = (preview.clone(), preview.clone());
    ui.panel()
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
            &[("panel_refresh", MinecraftButtonVariant::Secondary)],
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
                ("cancel", MinecraftButtonVariant::Secondary),
                ("panel_apply", MinecraftButtonVariant::Primary),
            ],
        ));
}

/** 在示例面板顶部添加标题。 */
fn panel_heading(
    ui: &mut Ui,
    preview: &Preview,
    width: f32,
    title: &'static str,
    subtitle: &'static str,
) {
    let label_width = (width - 108.0).max(1.0);
    ui.column().gap(0.0).content(|ui| {
        text_lines(ui, &preview.text(title).get(), label_width, 18.0, false);
    });
    ui.column().gap(0.0).content(|ui| {
        text_lines(ui, &preview.text(subtitle).get(), label_width, 13.0, false);
    });
}

/** 在示例面板中排列操作按钮。 */
fn panel_actions(
    preview: &Preview,
    action: &DemoAction,
    buttons: &'static [(&'static str, MinecraftButtonVariant)],
) -> impl Fn(&mut Ui) + 'static {
    let preview = preview.clone();
    let action = action.clone();
    move |ui| {
        for &(key, style) in buttons {
            let action = action.clone();
            ui.key(format!("button:{}", key), |ui| {
                ui.button(preview.text(key))
                    .height(32.0)
                    .font_size(13.0)
                    .padding(minecraftui::Insets::new(4.0, 0.0, 4.0, 0.0))
                    .variant(style)
                    .disabled(preview.disabled())
                    .on_activate(move |_| {
                        action.set(Some(key));
                    });
            });
        }
    }
}
