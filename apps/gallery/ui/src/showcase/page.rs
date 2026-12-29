/*! 组件总览、图标总览、独立示例和 Rust DSL 文档页。 */

use minecraftui::{
    CrossAxisAlignment, Label, Length, MinecraftButtonVariant, MinecraftIconSet,
    MinecraftSelectOption, Signal, Ui,
};

use crate::locales::messages;

use super::{
    OVERVIEW, PAGE_PADDING, Preview,
    catalog::{self, ComponentPage, Group, PAGES},
    combinations, icons, sidebar, sidebar_settings,
};

/** 详情页说明文字的字号。 */
const BODY_SIZE: f32 = 16.0;
/** 示例代码的字号。 */
const CODE_SIZE: f32 = 14.0;
/** 详情页面板的内容留白。 */
const PANEL_PADDING: f32 = 34.0;
/** 图标总览页的导航标识。 */
pub(super) const ICON_OVERVIEW: &str = "icon_overview";

/** 根据当前导航目标选择总览或组件详情内容。 */
pub(super) fn content(ui: &mut Ui, preview: &Preview) {
    let state = preview.clone();
    ui.navigation_with(&preview.nav, move |ui, id, _| {
        let page = catalog::find(&id);
        let key = match id.as_str() {
            ICON_OVERVIEW => ICON_OVERVIEW,
            super::combinations::ID => super::combinations::ID,
            sidebar_settings::ID => sidebar_settings::ID,
            _ => page.map_or(OVERVIEW, |page| page.name),
        };
        /* 各页使用独立的键，切换页面时释放当前页的示例树。 */
        ui.column().align(CrossAxisAlignment::Center).content(|ui| {
            ui.key(format!("column:{}", key), |ui| {
                ui.column()
                    .test_tag(key)
                    .width(Length::Fill)
                    .padding(PAGE_PADDING)
                    .gap(14.0)
                    .content(|ui| match page {
                        Some(page) => component(ui, &state, page),
                        None if key == ICON_OVERVIEW => icons(ui, &state),
                        None if key == super::combinations::ID => {
                            super::combinations::content(ui, &state);
                        }
                        None if key == sidebar_settings::ID => {
                            page_title(ui, &state, sidebar_settings::ID);
                            sidebar_settings::content(ui, &state);
                        }
                        None => overview(ui, &state),
                    });
            });
        });
    });
}

/** 构建图标总览页内容。 */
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
    ui.column().content(|ui| {
        text_lines(ui, &intro, preview.example_width(), BODY_SIZE, false);
    });
    icons::icon_overview(ui, preview);
}

/** 名称、类型和分组使用目录中的同一份元数据，筛选时只构建匹配的预览。 */
fn overview(ui: &mut Ui, preview: &Preview) {
    let query = ui.state(String::new());
    let category = ui.state(Some("all".to_owned()));
    let state = Preview {
        locked: Signal::new(false),
        ..preview.clone()
    };
    let width = preview.example_width();
    let scale = preview.font_scale.get().max(1.);
    let open = preview.clone();
    ui.row()
        .wrap(true)
        .align(CrossAxisAlignment::Center)
        .gap(8.)
        .content(|ui| {
            ui.text(preview.text(OVERVIEW))
                .font_size(23.)
                .wrap(true)
                .min_width((154. * scale).min(width));
            ui.button(preview.text("showcase_open"))
                .icon("blocks")
                .icon_size(18.)
                .font_size(15.)
                .test_tag("browse-views")
                .variant(MinecraftButtonVariant::Primary)
                .width((210. * scale).min(width))
                .height(42.)
                .on_activate(move |_| open.detail(combinations::ID));
        });
    let mut options = vec![MinecraftSelectOption::new(
        "all",
        state.text("showcase_all").get(),
    )];
    options.extend(
        Group::ALL
            .into_iter()
            .map(|group| MinecraftSelectOption::new(group.key(), state.text(group.key()).get())),
    );
    let inline = width >= 478. * scale;
    ui.row()
        .gap(8.)
        .wrap(true)
        .align(CrossAxisAlignment::Center)
        .content(|ui| {
            ui.text_field()
                .test_tag("catalog-query")
                .leading_icon("mc-magnifying-glass")
                .clearable(true)
                .min_width(if inline { 210. } else { width })
                .bind_text(&query)
                .placeholder(preview.text("showcase_search"));
            ui.select()
                .test_tag("catalog-filter")
                .height(42.)
                .width(if inline { 210. * scale } else { width })
                .options(options)
                .bind_value(&category);
        });

    ui.view(move |ui| {
        let locale = state.locale.get();
        let filter = query.get().trim().to_lowercase();
        let category_id = category.get().unwrap_or_else(|| "all".into());
        let matches = |page: &&ComponentPage| {
            (category_id == "all" || category_id == page.group.key())
                && (filter.is_empty()
                    || page.name.to_lowercase().contains(&filter)
                    || page.label(locale).to_lowercase().contains(&filter))
        };
        let count = PAGES.iter().filter(matches).count();
        if count == 0 {
            let clear = query.clone();
            let all = category.clone();
            ui.column().gap(12.).padding(12.).content(|ui| {
                ui.text(state.text("showcase_none"))
                    .test_tag("catalog-empty")
                    .wrap(true);
                ui.button(state.text("showcase_clear"))
                    .width(Length::Auto)
                    .min_width(140.)
                    .test_tag("catalog-clear")
                    .on_activate(move |_| {
                        clear.set(String::new());
                        all.set(Some("all".into()));
                    });
            });
            return;
        }
        let result =
            messages().format(locale, "showcase_results", &[("count", &count.to_string())]);
        ui.column().gap(12.).content(|ui| {
            ui.text(result).font_size(14.).color(0xffa5df87);
            for group in Group::ALL {
                let pages: Vec<_> = catalog::pages(group).filter(matches).collect();
                if pages.is_empty() {
                    continue;
                }
                let state = state.clone();
                let heading = state.text(group.key());
                ui.key(group.key(), |ui| {
                    ui.panel()
                        .header(move |ui| {
                            ui.text(heading.clone()).font_size(19.).wrap(true);
                        })
                        .gap(14.)
                        .content(move |ui| {
                            for (index, page) in pages.iter().copied().enumerate() {
                                ui.key(page.name, |ui| {
                                    if index > 0 {
                                        ui.divider().color(0xff58595a);
                                    }
                                    ui.column().gap(8.).content(|ui| {
                                        let navigate = state.clone();
                                        ui.row()
                                            .gap(8.)
                                            .align(CrossAxisAlignment::Center)
                                            .test_tag(format!("details-{}", page.name))
                                            .accessibility_label(page.label(locale).to_owned())
                                            .on_activate(move |_| navigate.detail(page.name))
                                            .content(|ui| {
                                                ui.icon(page.icon).size((20., 20.));
                                                ui.text(sidebar::page_label(&state, page))
                                                    .font_size(17.)
                                                    .wrap(true);
                                                if width >= 580. * scale {
                                                    ui.text(page.name)
                                                        .width(Length::Auto)
                                                        .font_size(14.)
                                                        .color(0xffa5df87);
                                                }
                                                ui.icon("chevron-right").size((20., 20.));
                                            });
                                        /* 总览可能同时展示多个示例。每个预览独享状态，不能抢先写入详情页的恢复键。 */
                                        let scope = ui.remember(|| {
                                            std::rc::Rc::new(minecraftui::UiState::default())
                                        });
                                        ui.provide_shared(scope, |ui| {
                                            ui.column()
                                                .test_tag("example")
                                                .gap(8.)
                                                .content(|ui| (page.render)(ui, &state));
                                        });
                                    });
                                });
                            }
                        });
                });
            }
        });
    });
}

/** 根据翻译键显示当前页面标题。 */
fn page_title(ui: &mut Ui, preview: &Preview, key: &'static str) {
    let state = preview.clone();
    ui.view(move |ui| {
        let title = messages().message(state.locale.get(), key);
        text_lines(ui, title, state.example_width(), 24.0, false);
    });
}

/** 先给出可操作示例与调用方式，再展开详细属性。组合入口保留返回路径。 */
fn component(ui: &mut Ui, preview: &Preview, page: &'static ComponentPage) {
    let state = if page.supports_disabling {
        preview.clone()
    } else {
        Preview {
            locked: Signal::new(false),
            ..preview.clone()
        }
    };
    let locale = state.locale.get();
    let width = state.example_width();
    let scale = state.font_scale.get().max(1.);
    if state.nav.previous().as_deref() == Some(combinations::ID) {
        let back = state.clone();
        ui.button(state.text("combo_back"))
            .test_tag("back-to-view")
            .icon("chevron-left")
            .icon_size(16.)
            .font_size(14.)
            .height(38.)
            .width((212. * scale).min(width))
            .on_activate(move |_| {
                back.nav.pop();
            });
    }
    ui.column().gap(6.).content(|ui| {
        ui.text(state.text(page.group.key()))
            .font_size(13.)
            .color(0xffd0d1d4);
        ui.row()
            .gap(10.)
            .align(CrossAxisAlignment::Center)
            .content(|ui| {
                ui.icon(page.icon).size((24., 24.));
                ui.text(page.label(locale).to_owned())
                    .font_size(24.)
                    .wrap(true);
            });
        ui.text(page.name)
            .font_size(15.)
            .color(0xffa5df87)
            .wrap(true);
        ui.text(page.description(locale))
            .font_size(BODY_SIZE)
            .wrap(true);
    });
    let split = width >= 855. * scale
        && matches!(
            page.group,
            Group::Basic | Group::Forms | Group::Feedback | Group::Cards
        );
    ui.row().gap(14.).wrap(true).content(|ui| {
        let live = if split { (width - 14.) * 0.54 } else { width };
        ui.column()
            .min_width(live)
            .width(live)
            .content(|ui| example_panel(ui, &state, page));
        let code = if split { width - live - 14. } else { width };
        ui.column().min_width(code).width(code).content(|ui| {
            let title = state.text("component_usage");
            ui.panel()
                .header(move |ui| {
                    ui.text(title.clone()).font_size(18.).wrap(true);
                })
                .gap(4.)
                .content(move |ui| combinations::rust_code(ui, &page.example.source()));
        });
    });
    combinations::examples_for(ui, &state, page.name);
    guide(ui, &state, page);
}

/** 在示例面板中运行登记的组件预览。 */
fn example_panel(ui: &mut Ui, preview: &Preview, page: &'static ComponentPage) {
    let title = preview.text("component_examples");
    let state = preview.clone();
    ui.key(format!("panel:{}", page.name), |ui| {
        ui.panel()
            .header(move |ui| {
                ui.text(title.clone()).font_size(18.0);
            })
            .gap(8.0)
            .content(move |ui| (page.render)(ui, &state));
    });
}

/** 展示组件使用说明和接口信息。 */
fn guide(ui: &mut Ui, preview: &Preview, page: &'static ComponentPage) {
    let state = preview.clone();
    ui.expansion_panel()
        .title(preview.text("component_api"))
        .content(move |ui| {
            let state = state.clone();
            ui.view(move |ui| {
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

/** 按类别列出组件属性或事件。 */
fn api_section(
    ui: &mut Ui,
    id: &'static str,
    preview: &Preview,
    label: &'static str,
    lines: impl FnOnce(&mut Ui),
) {
    ui.key(format!("column:{}", id), |ui| {
        ui.column().gap(4.0).content(|ui| {
            ui.text(preview.text(label)).font_size(17.0);
            ui.column().content(lines);
        });
    });
}

/** 按给定宽度折行显示说明或示例代码。 */
pub(super) fn text_lines(ui: &mut Ui, text: &str, width: f32, size: f32, code: bool) {
    /* 一段文字只挂载一个节点，字体回退和字号变化由 Label 的实测换行处理。 */
    ui.text(text.to_owned())
        .font_size(size)
        .max_width(width.max(1.0))
        .wrap(true)
        .color(if code { 0xffa5cf93 } else { 0xfff4f4f1 });
}

/** 按可用宽度拆出当前行及剩余文本。 */
pub(super) fn next_line(text: &str, width: f32, size: f32) -> (&str, &str) {
    let mut occupied = 0.0;
    let mut word_boundary = None;
    /* 英文尽量在单词边界换行，中文或较长的代码标识符按完整字符换行。 */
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
