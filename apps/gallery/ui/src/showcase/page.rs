//! 组件总览、图标总览、独立示例和 Rust DSL 文档页。

use minecraftui::{CrossAxisAlignment, Label, Length, MinecraftIconSet, Signal, Ui};

use crate::locales::messages;

use super::{
    OVERVIEW, PAGE_PADDING, Preview,
    catalog::{self, ComponentPage, Group, PAGES},
    icons, sidebar, sidebar_settings,
};

const BODY_SIZE: f32 = 16.0;
const CODE_SIZE: f32 = 14.0;
const PANEL_PADDING: f32 = 34.0;
pub(super) const ICON_OVERVIEW: &str = "icon_overview";

pub(super) fn content(ui: &mut Ui, preview: &Preview) {
    let state = preview.clone();
    ui.scope("selected_page", move |ui| {
        let id = state.page.get();
        let page = catalog::find(&id);
        let key = match id.as_str() {
            ICON_OVERVIEW => ICON_OVERVIEW,
            sidebar_settings::ID => sidebar_settings::ID,
            _ => page.map_or(OVERVIEW, |page| page.name),
        };
        // 各页使用独立的键，切换页面时释放当前页的示例树。
        ui.column("viewport")
            .align(CrossAxisAlignment::Center)
            .content(|ui| {
                ui.column(key)
                    .width(Length::Fill)
                    .padding(PAGE_PADDING)
                    .gap(14.0)
                    .content(|ui| match page {
                        Some(page) => component(ui, &state, page),
                        None if key == ICON_OVERVIEW => icons(ui, &state),
                        None if key == sidebar_settings::ID => {
                            page_title(ui, &state, sidebar_settings::ID);
                            sidebar_settings::content(ui, &state);
                        }
                        None => overview(ui, &state),
                    });
            });
    });
}

fn icons(ui: &mut Ui, preview: &Preview) {
    page_title(ui, preview, ICON_OVERVIEW);
    let locale = preview.locale.get();
    let count = [
        MinecraftIconSet::Normal,
        MinecraftIconSet::Key,
        MinecraftIconSet::Color,
    ]
    .into_iter()
    .map(|set| set.names().len())
    .sum::<usize>();
    let intro = messages().format(
        locale,
        "icon_overview_intro",
        &[("count", &locale.number(count as u32))],
    );
    ui.column("intro").content(|ui| {
        text_lines(ui, &intro, preview.example_width(), BODY_SIZE, false);
    });
    icons::icon_overview(ui, preview);
}

fn overview(ui: &mut Ui, preview: &Preview) {
    page_title(ui, preview, OVERVIEW);
    let state = Preview {
        locked: Signal::new(false),
        ..preview.clone()
    };
    ui.scope("overview_intro", {
        let state = state.clone();
        move |ui| {
            let count = PAGES.len().to_string();
            let intro =
                messages().format(state.locale.get(), "overview_intro", &[("count", &count)]);
            text_lines(ui, &intro, state.example_width(), BODY_SIZE, false);
        }
    });

    // 同组控件共用一个面板。详情和总览调用同一套示例，交互及状态保持一致。
    for group in Group::ALL {
        let state = state.clone();
        ui.minecraft_panel(group.key())
            .title(preview.text(group.key()))
            .gap(16.0)
            .content(move |ui| {
                for page in catalog::pages(group) {
                    ui.column(page.name).gap(8.0).content(|ui| {
                        ui.minecraft_text("title")
                            .text(sidebar::page_label(&state, page))
                            .font_size(18.0);
                        ui.column("example")
                            .gap(8.0)
                            .content(|ui| (page.render)(ui, &state));
                    });
                }
            });
    }
}

fn page_title(ui: &mut Ui, preview: &Preview, key: &'static str) {
    let state = preview.clone();
    ui.scope("page_title", move |ui| {
        let title = messages().message(state.locale.get(), key);
        text_lines(ui, title, state.example_width(), 24.0, false);
    });
}

fn component(ui: &mut Ui, preview: &Preview, page: &'static ComponentPage) {
    let state = preview.clone();
    ui.scope("description", move |ui| {
        let locale = state.locale.get();
        let width = state.example_width();
        ui.minecraft_text("component_group")
            .text(state.text(page.group.key()))
            .font_size(13.0)
            .color(0xffd0d1d4);
        ui.column("page_title")
            .content(|ui| text_lines(ui, page.label(locale), width, 24.0, false));
        ui.column("rust_type")
            .content(|ui| text_lines(ui, page.name, width, 15.0, true));
        ui.column("description_rows").content(|ui| {
            text_lines(ui, &page.description(locale), width, BODY_SIZE, false);
        });
    });

    if page.supports_disabling {
        example_panel(ui, preview, page);
    } else {
        // 仅组成示例的子控件有禁用能力时，保留该示例的交互。
        let preview = Preview {
            locked: Signal::new(false),
            ..preview.clone()
        };
        example_panel(ui, &preview, page);
    }
    guide(ui, preview, page);
}

fn example_panel(ui: &mut Ui, preview: &Preview, page: &'static ComponentPage) {
    let title = preview.text("component_examples");
    let state = preview.clone();
    ui.minecraft_panel(page.name)
        .header(move |ui| {
            ui.minecraft_text("name")
                .text(title.clone())
                .font_size(18.0);
        })
        .gap(8.0)
        .content(move |ui| (page.render)(ui, &state));
}

fn guide(ui: &mut Ui, preview: &Preview, page: &'static ComponentPage) {
    let state = preview.clone();
    ui.minecraft_panel("usage")
        .title(preview.text("component_usage"))
        .gap(10.0)
        .content(move |ui| {
            let state = state.clone();
            ui.scope("usage_text", move |ui| {
                let width = (state.example_width() - PANEL_PADDING).max(1.0);
                ui.column("dsl")
                    .gap(0.0)
                    .content(|ui| text_lines(ui, page.dsl.trim(), width, CODE_SIZE, true));
            });
        });

    let state = preview.clone();
    ui.minecraft_panel("api")
        .title(preview.text("component_api"))
        .gap(10.0)
        .content(move |ui| {
            let state = state.clone();
            ui.scope("api_text", move |ui| {
                let locale = state.locale.get();
                let width = (state.example_width() - PANEL_PADDING).max(1.0);
                api_section(ui, "properties", &state, "component_properties", |ui| {
                    text_lines(ui, &page.properties.join(", "), width, CODE_SIZE, true);
                });
                api_section(ui, "usage", &state, "component_api_usage", |ui| {
                    text_lines(ui, &page.usage(locale), width, BODY_SIZE, false);
                });
                if page.properties.contains(&"elevation") {
                    api_section(ui, "elevation", &state, "component_api_elevation", |ui| {
                        text_lines(
                            ui,
                            messages().message(locale, "component_api_elevation_usage"),
                            width,
                            BODY_SIZE,
                            false,
                        );
                    });
                }
                if !page.events.is_empty() {
                    api_section(ui, "events", &state, "component_api_events", |ui| {
                        text_lines(ui, &page.events.join("\n"), width, CODE_SIZE, true);
                    });
                }
                api_section(ui, "layout", &state, "component_api_layout", |ui| {
                    text_lines(
                        ui,
                        messages().message(locale, "component_api_layout_usage"),
                        width,
                        BODY_SIZE,
                        false,
                    );
                });
            });
        });
}

fn api_section(
    ui: &mut Ui,
    id: &'static str,
    preview: &Preview,
    label: &'static str,
    lines: impl FnOnce(&mut Ui),
) {
    ui.column(id).gap(4.0).content(|ui| {
        ui.minecraft_text("title")
            .text(preview.text(label))
            .font_size(17.0);
        ui.column("body").content(lines);
    });
}

pub(super) fn text_lines(ui: &mut Ui, text: &str, width: f32, size: f32, code: bool) {
    // 一段文字只挂载一个节点，字体回退和字号变化由 Label 的实测换行处理。
    ui.minecraft_text("lines")
        .text(text.to_owned())
        .font_size(size)
        .max_width(width.max(1.0))
        .wrap(true)
        .color(if code { 0xffa5cf93 } else { 0xfff4f4f1 });
}

pub(super) fn next_line(text: &str, width: f32, size: f32) -> (&str, &str) {
    let mut occupied = 0.0;
    let mut word_boundary = None;
    // 英文尽量在单词边界换行，中文或较长的代码标识符按完整字符换行。
    for (index, letter) in text.char_indices() {
        occupied += Label::estimate(letter) * size;
        if occupied > width && index != 0 {
            let end = word_boundary.unwrap_or(index);
            return (text[..end].trim_end(), &text[end..]);
        }
        if letter.is_whitespace() && index != 0 && !text[..index].trim().is_empty() {
            word_boundary = Some(index);
        }
    }
    (text, "")
}
