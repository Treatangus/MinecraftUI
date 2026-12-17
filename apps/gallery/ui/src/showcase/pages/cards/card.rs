//! 卡片组合、交互和各内容分区的示例。

use minecraftui::{Binding, MinecraftButtonStyle, Signal, Ui};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::pages::layout::example_support::{
    DemoAction, action_result, demo_heading, demo_width, wrapped_label,
};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCard",
    group: Group::Cards,
    icon: "world",
    supports_disabling: true,
    render: card,
    properties: &[
        "title_text",
        "subtitle_text",
        "body_text",
        "clickable",
        "href",
        "to",
        "disabled",
        "content",
        "actions",
        "gap",
        "prepend",
        "title",
        "subtitle",
        "append",
        "item",
        "text",
    ],
    events: &["on_click(FnMut())", "on_navigate(FnMut(&str))"],
    dsl: r#"
ui.minecraft_card("realm").content(|ui| {
    ui.minecraft_card_item("header")
        .title_text("Realm save")
        .subtitle_text("Last played today at 18:40")
        .prepend(|ui| { ui.minecraft_named_icon("star", "mc-star"); });
    ui.minecraft_card_text("body").text("Experimental gameplay");
    ui.minecraft_card_actions("actions").content(|ui| {
        ui.minecraft_button("play").text("Enter");
    });
});
ui.minecraft_card("site").href("https://example.com")
    .title_text("Link card")
    .on_navigate(|target| { /* Open target */ });
"#,
};

fn card(ui: &mut Ui, preview: &Preview) {
    let action = Signal::new(None);
    let width = demo_width(preview).min(420.0);
    let content = preview.clone();
    let actions = action.clone();
    demo_heading(ui, preview, "card_composed");
    ui.minecraft_card("realm").width(width).content(move |ui| {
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
        .on_click(move || {
            active.set(Some("card_clickable"));
        });
    let last_target = Signal::new(String::new());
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
    ui.minecraft_text("target").text(Binding::derive(move || {
        if last_action.get() == Some("card_link") {
            last_target.get()
        } else {
            String::new()
        }
    }));
    action_result(ui, preview, action);
}

fn interaction_card<'a>(
    ui: &'a mut Ui,
    preview: &Preview,
    title: &'static str,
    subtitle: &'static str,
    width: f32,
) -> minecraftui::Builder<'a, minecraftui::MinecraftCard> {
    // 交互卡片只挂展示子节点，卡片本身接收整块点击。
    let title_text = wrapped_label(preview.text(title), width - 36.0, 18.0);
    let subtitle = wrapped_label(preview.text(subtitle), width - 36.0, 13.0);
    ui.minecraft_card(title).width(width).content(move |ui| {
        ui.minecraft_card_item("header")
            .title_text(title_text.clone())
            .subtitle_text(subtitle.clone());
    })
}

fn realm_item(ui: &mut Ui, preview: &Preview, width: f32) {
    let narrow = width < 238.0;
    let content = preview.clone();
    let label_width = if narrow { width - 36.0 } else { width - 156.0 };
    let title = wrapped_label(preview.text("card_realm_title"), label_width, 18.0);
    let subtitle = wrapped_label(preview.text("card_realm_subtitle"), label_width, 13.0);
    let item = ui
        .minecraft_card_item("realm_item")
        .title(move |ui| {
            ui.minecraft_card_title("title").text(title.clone());
        })
        .subtitle(move |ui| {
            ui.minecraft_card_subtitle("subtitle")
                .text(subtitle.clone());
        });
    if narrow {
        drop(item);
        ui.row("markers")
            .padding(minecraftui::Insets::new(16.0, 0.0, 16.0, 8.0))
            .gap(8.0)
            .content(|ui| {
                ui.minecraft_named_icon("star", "mc-star")
                    .size((20.0, 28.0))
                    .icon_size(18.0);
                resource_badge(ui, &content);
            });
    } else {
        item.prepend_width(24.0)
            .prepend(|ui| {
                ui.minecraft_named_icon("star", "mc-star")
                    .height(42.0)
                    .icon_size(24.0);
            })
            .append_width(72.0)
            .append(move |ui| resource_badge(ui, &content));
    }
}

fn resource_badge(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_badge("resources")
        .text("3")
        .anchor(preview.text("card_resources"))
        .height(42.0);
}

fn realm_text(ui: &mut Ui, preview: &Preview, width: f32) {
    ui.minecraft_card_text("body").text(wrapped_label(
        preview.text("card_realm_body"),
        width - 36.0,
        15.0,
    ));
}

fn realm_actions(ui: &mut Ui, preview: &Preview, action: &DemoAction, width: f32) {
    const ACTIONS: [(&str, MinecraftButtonStyle); 2] = [
        ("card_manage", MinecraftButtonStyle::Gray),
        ("card_enter", MinecraftButtonStyle::Green),
    ];
    let compose = |buttons: &'static [(&'static str, MinecraftButtonStyle)]| {
        let content = preview.clone();
        let action = action.clone();
        move |ui: &mut Ui| {
            for &(key, style) in buttons {
                let action = action.clone();
                let button = ui
                    .minecraft_button(key)
                    .text(content.text(key))
                    .height(34.0)
                    .padding(minecraftui::Insets::new(4.0, 0.0, 4.0, 0.0))
                    .font_size(if width >= 220.0 { 15.0 } else { 12.0 })
                    .style(style)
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
        ui.minecraft_card_actions("manage")
            .content(compose(&ACTIONS[..1]));
        ui.minecraft_card_actions("enter")
            .content(compose(&ACTIONS[1..]));
    } else {
        ui.minecraft_card_actions("actions")
            .content(compose(&ACTIONS));
    }
}

pub(in crate::showcase) const CARD_ITEM_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardItem",
    group: Group::Cards,
    icon: "fill",
    supports_disabling: false,
    render: card_item,
    properties: &[
        "title_text",
        "subtitle_text",
        "prepend",
        "append",
        "prepend_width",
        "append_width",
        "title",
        "subtitle",
        "content",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_card_item("world_identity")
    .title_text("Forest")
    .subtitle_text("Survival")
    .prepend(|ui| { ui.minecraft_icon("world", MinecraftIconSet::Normal, "world"); });
"#,
};

fn card_item(ui: &mut Ui, preview: &Preview) {
    let width = demo_width(preview).min(420.0);
    let content = preview.clone();
    ui.minecraft_card("item_preview")
        .width(width)
        .content(move |ui| {
            realm_item(ui, &content, width);
        });
}

pub(in crate::showcase) const CARD_TITLE_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardTitle",
    group: Group::Cards,
    icon: "marquee-lock",
    supports_disabling: false,
    render: card_title,
    properties: &["text", "font_size", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_card_title("title")
    .text("Forest world")
    .font_size(20.0);
"#,
};

fn card_title(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    ui.minecraft_card("world").width(width).content(move |ui| {
        realm_item(ui, &content, width);
        ui.minecraft_card_title("large")
            .text(wrapped_label(
                content.text("appbar_world"),
                width - 36.0,
                24.0,
            ))
            .font_size(24.0)
            .padding(minecraftui::Insets::new(16.0, 0.0, 16.0, 16.0));
    });
}

pub(in crate::showcase) const CARD_SUBTITLE_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardSubtitle",
    group: Group::Cards,
    icon: "marquee-subtract",
    supports_disabling: false,
    render: card_subtitle,
    properties: &["text", "font_size", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_card_subtitle("mode")
    .text("Survival")
    .font_size(13.0);
"#,
};

fn card_subtitle(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    ui.minecraft_card("world").width(width).content(move |ui| {
        realm_item(ui, &content, width);
        ui.minecraft_card_subtitle("large")
            .text(wrapped_label(
                content.text("scroll_two"),
                width - 36.0,
                16.0,
            ))
            .font_size(16.0)
            .padding(minecraftui::Insets::new(16.0, 0.0, 16.0, 16.0));
    });
}

pub(in crate::showcase) const CARD_TEXT_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardText",
    group: Group::Cards,
    icon: "marquee-remove",
    supports_disabling: false,
    render: card_text,
    properties: &["text", "font_size", "leading", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_card_text("description")
    .text("Seed: 42")
    .leading(true);
"#,
};

fn card_text(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    ui.minecraft_card("world").width(width).content(move |ui| {
        realm_item(ui, &content, width);
        realm_text(ui, &content, width);
    });
    let content = preview.clone();
    ui.minecraft_card("leading_text")
        .width(width)
        .content(move |ui| {
            ui.minecraft_card_text("body")
                .text(wrapped_label(
                    content.text("card_realm_body"),
                    width - 36.0,
                    14.0,
                ))
                .font_size(14.0)
                .leading(true);
        });
}

pub(in crate::showcase) const CARD_ACTIONS_PAGE: ComponentPage = ComponentPage {
    name: "MinecraftCardActions",
    group: Group::Cards,
    icon: "save",
    supports_disabling: false,
    render: card_actions,
    properties: &["leading", "content"],
    events: &[],
    dsl: r#"
ui.minecraft_card_actions("actions")
    .content(|ui| {
        ui.minecraft_button("play").text("Play");
        ui.minecraft_button("edit").text("Edit");
    });
"#,
};

fn card_actions(ui: &mut Ui, preview: &Preview) {
    let content = preview.clone();
    let width = demo_width(preview).min(420.0);
    let action = Signal::new(None);
    let actions = action.clone();
    ui.minecraft_card("world").width(width).content(move |ui| {
        realm_item(ui, &content, width);
        realm_actions(ui, &content, &actions, width);
    });
    action_result(ui, preview, action);
}
