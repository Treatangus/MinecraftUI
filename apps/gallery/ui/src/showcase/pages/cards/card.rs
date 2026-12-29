/*! 卡片组合、交互和各内容分区的示例。 */

use minecraftui::{Binding, MinecraftButtonVariant, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::pages::layout::example_support::{
    DemoAction, action_result, demo_heading, demo_width, wrapped_label,
};

/** 卡片容器页的属性与预览入口。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCard",
    group: Group::Cards,
    icon: "world",
    supports_disabling: true,
    render: card,
    properties: &[
        "variant",
        "frame",
        "leading_content",
        "trailing_content",
        "title_content",
        "supporting_content",
        "description",
        "title_text",
        "body_text",
        "clickable",
        "href",
        "to",
        "disabled",
        "content",
        "actions",
        "gap",
        "item",
        "text",
    ],
    events: &[
        "on_activate(FnMut(InputSource))",
        "on_navigate(FnMut(&str))",
    ],
    example: sample!(cards::card),
};

/** 组合演示卡片分区及整体交互。 */
fn card(ui: &mut Ui, preview: &Preview) {
    let action = ui.state(None);
    let width = demo_width(preview).min(420.0);
    let content = preview.clone();
    let actions = action.clone();
    demo_heading(ui, preview, "card_composed");
    ui.card()
        .variant(minecraftui::MinecraftCardVariant::Outlined)
        .width(width)
        .content(move |ui| {
            realm_item(ui, &content, width);
            realm_text(ui, &content, width);
            realm_actions(ui, &content, &actions, width);
        });

    demo_heading(ui, preview, "card_interactions");
    let width = width.min(360.0);
    let active = action.clone();
    interaction_card(ui, preview, "card_clickable", "card_clickable_hint", width)
        .clickable(true)
        .disabled(preview.disabled())
        .on_activate(move |_| {
            active.set(Some("card_clickable"));
        });
    let last_target = ui.state(String::new());
    let selected = last_target.clone();
    let clicked = action.clone();
    interaction_card(ui, preview, "card_link", "card_link_hint", width)
        .href("https://example.com")
        .disabled(preview.disabled())
        .on_navigate(move |target| {
            selected.set(target.to_owned());
            clicked.set(Some("card_link"));
        });
    interaction_card(ui, preview, "card_disabled", "card_disabled_hint", width)
        .clickable(true)
        .disabled(true);
    let last_action = action.clone();
    ui.text(Binding::derive(move || {
        if last_action.get() == Some("card_link") {
            last_target.get()
        } else {
            String::new()
        }
    }));
    action_result(ui, preview, action);
}

/** 构建包含可独立操作子项的卡片。 */
fn interaction_card<'a>(
    ui: &'a mut Ui,
    preview: &Preview,
    title: &'static str,
    subtitle: &'static str,
    width: f32,
) -> minecraftui::Builder<'a, minecraftui::MinecraftCard> {
    /* 交互卡片只挂展示子节点，卡片本身接收整块点击。 */
    let title_text = wrapped_label(preview.text(title), width - 36.0, 18.0);
    let subtitle = wrapped_label(preview.text(subtitle), width - 36.0, 13.0);
    ui.card().width(width).content(move |ui| {
        ui.card_item()
            .title_text(title_text.clone())
            .description(subtitle.clone());
    })
}

/** 构建领域服务信息条目。 */
fn realm_item(ui: &mut Ui, preview: &Preview, width: f32) {
    let narrow = width < 238.0;
    let content = preview.clone();
    let label_width = if narrow { width - 36.0 } else { width - 156.0 };
    let title = wrapped_label(preview.text("card_realm_title"), label_width, 18.0);
    let subtitle = wrapped_label(preview.text("card_realm_subtitle"), label_width, 13.0);
    let item = ui
        .card_item()
        .title_content(move |ui| {
            ui.card_title().text(title.clone());
        })
        .supporting_content(move |ui| {
            ui.card_subtitle().text(subtitle.clone());
        });
    if narrow {
        ui.row()
            .padding(minecraftui::Insets::new(16.0, 0.0, 16.0, 8.0))
            .gap(8.0)
            .content(|ui| {
                ui.icon("mc-star").size((20.0, 28.0)).icon_size(18.0);
                resource_badge(ui, &content);
            });
    } else {
        item.prepend_width(24.0)
            .leading_content(|ui| {
                ui.icon("mc-star").height(42.0).icon_size(24.0);
            })
            .append_width(72.0)
            .trailing_content(move |ui| resource_badge(ui, &content));
    }
}

/** 在资源卡片中展示徽标。 */
fn resource_badge(ui: &mut Ui, preview: &Preview) {
    ui.badge()
        .text("3")
        .anchor(preview.text("card_resources"))
        .height(42.0);
}

/** 展示领域服务卡片中的说明文字。 */
fn realm_text(ui: &mut Ui, preview: &Preview, width: f32) {
    ui.card_text().text(wrapped_label(
        preview.text("card_realm_body"),
        width - 36.0,
        15.0,
    ));
}

/** 添加领域服务卡片的操作按钮。 */
fn realm_actions(ui: &mut Ui, preview: &Preview, action: &DemoAction, width: f32) {
    /** 卡片示例使用的操作标签与按钮样式。 */
    const ACTIONS: [(&str, MinecraftButtonVariant); 2] = [
        ("card_manage", MinecraftButtonVariant::Secondary),
        ("card_enter", MinecraftButtonVariant::Primary),
    ];
    let compose = |buttons: &'static [(&'static str, MinecraftButtonVariant)]| {
        let content = preview.clone();
        let action = action.clone();
        move |ui: &mut Ui| {
            for &(key, style) in buttons {
                let action = action.clone();
                let button = ui
                    .button(content.text(key))
                    .height(34.0)
                    .padding(minecraftui::Insets::new(4.0, 0.0, 4.0, 0.0))
                    .font_size(if width >= 220.0 { 15.0 } else { 12.0 })
                    .variant(style)
                    .disabled(content.disabled())
                    .on_activate(move |_| {
                        action.set(Some(key));
                    });
                if width >= 300.0 {
                    button.width(130.0);
                }
            }
        }
    };
    if width < 180.0 {
        ui.card_actions().content(compose(&ACTIONS[..1]));
        ui.card_actions().content(compose(&ACTIONS[1..]));
    } else {
        ui.card_actions().content(compose(&ACTIONS));
    }
}

/** 卡片条目页的内容区域配置。 */
pub(in crate::showcase) const CARD_ITEM_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardItem",
    group: Group::Cards,
    icon: "fill",
    supports_disabling: false,
    render: card_item,
    properties: &[
        "title_text",
        "description",
        "leading_content",
        "trailing_content",
        "prepend_width",
        "append_width",
        "title_content",
        "supporting_content",
        "content",
    ],
    events: &[],
    example: sample!(cards::card_item),
};

/** 展示卡片条目的正文和两侧内容。 */
fn card_item(ui: &mut Ui, preview: &Preview) {
    let width = demo_width(preview).min(420.0);
    let content = preview.clone();
    ui.card().width(width).content(move |ui| {
        realm_item(ui, &content, width);
    });
}

/** 卡片标题页的属性清单。 */
pub(in crate::showcase) const CARD_TITLE_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardTitle",
    group: Group::Cards,
    icon: "marquee-lock",
    supports_disabling: false,
    render: card_title,
    properties: &["text", "font_size", "content"],
    events: &[],
    example: sample!(cards::card_title),
};

/** 在卡片顶部展示标题文本。 */
fn card_title(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    ui.card().width(width).content(move |ui| {
        realm_item(ui, &content, width);
        ui.card_title()
            .text(wrapped_label(
                content.text("appbar_world"),
                width - 36.0,
                24.0,
            ))
            .font_size(24.0)
            .padding(minecraftui::Insets::new(16.0, 0.0, 16.0, 16.0));
    });
}

/** 卡片副标题页的属性清单。 */
pub(in crate::showcase) const CARD_SUBTITLE_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardSubtitle",
    group: Group::Cards,
    icon: "marquee-subtract",
    supports_disabling: false,
    render: card_subtitle,
    properties: &["text", "font_size", "content"],
    events: &[],
    example: sample!(cards::card_subtitle),
};

/** 演示主标题与补充说明的层次。 */
fn card_subtitle(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    ui.card().width(width).content(move |ui| {
        realm_item(ui, &content, width);
        ui.card_subtitle()
            .text(wrapped_label(
                content.text("scroll_two"),
                width - 36.0,
                16.0,
            ))
            .font_size(16.0)
            .padding(minecraftui::Insets::new(16.0, 0.0, 16.0, 16.0));
    });
}

/** 卡片正文页的内容与样式属性。 */
pub(in crate::showcase) const CARD_TEXT_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardText",
    group: Group::Cards,
    icon: "marquee-remove",
    supports_disabling: false,
    render: card_text,
    properties: &["text", "font_size", "leading", "content"],
    events: &[],
    example: sample!(cards::card_text),
};

/** 在卡片内显示多行说明文字。 */
fn card_text(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    ui.card().width(width).content(move |ui| {
        realm_item(ui, &content, width);
        realm_text(ui, &content, width);
    });
    let content = preview.clone();
    ui.card().width(width).content(move |ui| {
        ui.card_text()
            .text(wrapped_label(
                content.text("card_realm_body"),
                width - 36.0,
                14.0,
            ))
            .font_size(14.0)
            .leading(true);
    });
}

/** 卡片操作区页的接口清单。 */
pub(in crate::showcase) const CARD_ACTIONS_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardActions",
    group: Group::Cards,
    icon: "save",
    supports_disabling: false,
    render: card_actions,
    properties: &["leading", "content"],
    events: &[],
    example: sample!(cards::card_actions),
};

/** 展示卡片中多个操作按钮的排列方式。 */
fn card_actions(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    let action = ui.state(None);
    let actions = action.clone();
    ui.card().width(width).content(move |ui| {
        realm_item(ui, &content, width);
        realm_actions(ui, &content, &actions, width);
    });
    action_result(ui, preview, action);
}
