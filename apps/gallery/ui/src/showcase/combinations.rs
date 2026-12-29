/*! 同页对照操作结果、调用代码和 View 实现，示例源码直接参与 Gallery 构建。 */
use super::{Preview, catalog};
use minecraftui::{
    CrossAxisAlignment, Density, Length, Locale, MinecraftButtonVariant, MinecraftSelectOption,
    Signal, Ui,
};

/** 组合示例中嵌套设置的调用方式。 */
mod advanced;
/** 对话框内部编辑草稿，页面只读取最终保存的结果。 */
mod audio;
/** 页面只传入标题和数值，复用同一组输入约束。 */
mod controls;
/** 组合示例中单个下载任务的调用方式。 */
mod downloads;
/** 将两个模组交给同一个可复用的操作行。 */
mod mods;
/** 同一个设置行调用两次，父页面接收语义事件。 */
mod notifications;
/** 在页面中使用账户编辑表单。 */
mod profile;
/** 在页面中创建可复用的显示设置分区。 */
mod rendering;
/** 示例目录只提供数据，查询逻辑由搜索视图封装。 */
mod search;
/** 两种阅读尺寸都引用正在使用的源文件。阅读模式与演示状态互相独立。 */
mod source;
/** 两个版本分组复用同一个构造函数。 */
mod versions;

/** 组合示例页的稳定导航标识。 */
pub(super) const ID: &str = "combinations";

/** 页面只保存浏览偏好。示例业务状态由各自的调用函数创建，重置时只替换示例树。 */
#[derive(Clone)]
pub(super) struct Browser {
    /** 当前示例的稳定标识，供原生选择框直接绑定。 */
    selected: Signal<Option<String>>,
    /** 是否按紧凑密度展示示例。 */
    pub(super) compact: Signal<bool>,
    /** 重置时递增，触发当前示例局部重新挂载。 */
    revision: Signal<u32>,
}

impl Default for Browser {
    /** 首次打开时选中第一个示例，使用紧凑密度。 */
    fn default() -> Self {
        Self {
            selected: Signal::new(Some(EXAMPLES[0].id.to_owned())),
            compact: Signal::new(true),
            revision: Signal::new(0),
        }
    }
}

impl Browser {
    /** 返回选择项在当前目录中的位置，找不到时回到首项。 */
    fn index(&self) -> usize {
        let current = self.selected.get();
        EXAMPLES
            .iter()
            .position(|item| Some(item.id) == current.as_deref())
            .unwrap_or(0)
    }

    /** 取得经目录校验的当前示例标识。 */
    pub(super) fn selected_id(&self) -> &'static str {
        EXAMPLES[self.index()].id
    }

    /** 恢复仍有效的示例、密度及返回路径。 */
    pub(super) fn restore(&self, page: &str, state: &crate::GalleryNavigation) -> bool {
        let index = EXAMPLES
            .iter()
            .position(|item| item.id == state.example)
            .unwrap_or_default();
        self.choose(index);
        self.compact.set(state.compact_example);
        state.from_example
            && EXAMPLES[index].id == state.example
            && EXAMPLES[index].components.contains(&page)
    }

    /** 按目录顺序选择示例，越过末尾后回到开头。 */
    fn choose(&self, index: usize) {
        self.selected
            .set(Some(EXAMPLES[index % EXAMPLES.len()].id.to_owned()));
    }
}

/** 页面的元数据描述示例用途，调用和实现两份代码来自下方注册的真实文件。 */
struct Example {
    /** 示例在导航恢复与重声明间共用的稳定标识。 */
    id: &'static str,
    /** 英文和简体中文的显示名称。 */
    names: [&'static str; 2],
    /** 两种语言下可直接尝试的交互提示。 */
    instructions: [&'static str; 2],
    /** 介绍该示例展示的组合与状态能力。 */
    concepts: [&'static str; 2],
    /** 示例选择器中的内置图标名。 */
    icon: &'static str,
    /** 可从本示例直接打开的原生控件说明页。 */
    components: &'static [&'static str],
    /** 依据语言与尺寸密度构建实际示例的函数。 */
    render: fn(&mut Ui, bool, Density),
    /** 演示调用者如何准备状态和处理事件的源码。 */
    usage: &'static str,
    /** 复用控件的实际实现源码。 */
    source: &'static str,
    /** 从 Gallery 源码根目录定位控件实现的相对路径。 */
    path: &'static str,
}

/** 从示例清单生成导航信息和双语说明。 */
macro_rules! examples {
    ($( $id:ident, $file:literal, $icon:literal, [$en:literal, $zh:literal],
        [$instruction:literal, $hint:literal], [$concept:literal, $explanation:literal],
        [$($name:literal),+]; )+) => {
        /** 按展示顺序保存各组合示例的名称、说明和关联控件。 */
        const EXAMPLES: &[Example] = &[
            $(Example {
                id: stringify!($id),
                names: [$en, $zh],
                instructions: [$instruction, $hint],
                concepts: [$concept, $explanation],
                icon: $icon,
                components: &[$(concat!("Minecraft", $name)),+],
                render: $id::show,
                usage: include_str!(concat!("combinations/", stringify!($id), ".rs")),
                source: include_str!(concat!("../", $file)),
                path: $file,
            }),+
        ];
    }
}

examples! {
    notifications, "views/notification.rs", "players", ["Notification row", "通知设置行"],
        ["Tap a row to toggle it. Tap ? for details.", "点整行切换，点 ? 看说明。"],
        ["The parent owns both switch values. Each row can show its own details.",
         "两行复用同一个 View，父级保存开关值，每行独立展开说明。"],
        ["Switch", "IconButton", "Icon", "Section"];

    controls, "views/sensitivity.rs", "cursor-fill", ["Linked inputs", "灵敏度联动"],
        ["Drag the slider or edit the percentage. The other input follows.", "拖动滑块，或直接输入数值。"],
        ["Each slider shares a value with its number field. The pairs are independent.",
         "每组滑块和数字框绑定同一个值，两组设置互不影响。"],
        ["Slider", "NumberInput"];

    audio, "dialogs/audio.rs", "mc-x-sound-block", ["Custom dialog", "自定义弹窗"],
        ["Edit the volume. Compare Cancel and Done.", "改动音量，试试取消和完成。"],
        ["Each opening creates a fresh draft. Only confirmation commits it to the page.",
         "弹窗复用页面的音量表单，点完成才把草稿写回页面。"],
        ["Dialog", "Slider", "Button", "Divider"];

    versions, "views/versions.rs", "cube", ["Version picker", "版本选择器"],
        ["Select a version, then collapse and reopen its group.", "选好版本，再收起分组。"],
        ["Stable keys keep each group’s selection independent when the list changes.",
         "分组用稳定键保留选择，收起时标题显示已选版本。"],
        ["List", "ListItem", "Image"];

    rendering, "views/rendering.rs", "eye", ["Display settings", "渲染设置"],
        ["Change the renderer or the view distance in this preview.", "调整视距，仅影响当前示例。"],
        ["The section passes its density to the labels and editors inside.",
         "分区统一设置间距，标签与选择框在窄屏自动换行。"],
        ["Section", "Select", "Switch", "Slider"];

    mods, "views/mods.rs", "blocks", ["Mod actions", "模组操作"],
        ["Toggle a mod, then restore it from its menu.", "点整行切换，右侧菜单可恢复。"],
        ["The row toggles the mod. Opening its menu leaves the switch alone.",
         "整行负责切换模组，菜单独立处理点击，开关不会误触。"],
        ["Image", "Switch", "Menu"];

    downloads, "views/downloads.rs", "download", ["Download task", "下载任务"],
        ["Pause the simulated task and check which actions remain available.", "点 +5% 模拟下载，再试试暂停。"],
        ["Progress and pause state determine the label, bar and available buttons.",
         "进度和暂停状态共同决定提示文字和可用按钮。"],
        ["Image", "Progress", "Button"];

    profile, "views/profile.rs", "edit", ["Profile editor", "账户编辑"],
        ["Edit the draft and save a new name. Try entering only spaces.", "改名并保存，试试只输入空格。"],
        ["The field owns a draft. The saved name and avatar update together on submission.",
         "输入框先保留草稿，保存后同步更新名称和头像首字母。"],
        ["Avatar", "Chip", "TextField", "Button"];

    advanced, "views/advanced.rs", "settings", ["Nested options", "嵌套设置"],
        ["Change the particle count, disable particles, then enable them again.", "调节数量，关闭再打开粒子效果。"],
        ["Visibility hides the nested controls without discarding their local state.",
         "隐藏时保留滑块实例，再次展开仍是刚才的数值。"],
        ["ExpansionPanel", "Section", "Switch", "Slider"];

    search, "views/search.rs", "magnifying-glass", ["Search and filter", "搜索与筛选"],
        ["Search for Ocean and turn on Installed only.", "搜 Ocean，勾选仅显示已安装。"],
        ["The query and the filter drive the same result list and its empty state.",
         "搜索词和安装状态共同筛选资源包，空结果时也能改条件。"],
        ["TextField", "Checkbox", "List"];
}

/** 导航与工具栏根据可用空间独立排布，示例本身始终处于同一个声明位置。 */
#[derive(Clone, Copy)]
struct PageLayout {
    /** 扣除侧栏和页边距后的逻辑宽度。 */
    width: f32,
    /** 用于放大响应式断点的字号倍率，最小为一。 */
    scale: f32,
    /** 是否有足够空间并排展示预览和代码。 */
    split: bool,
    /** 是否可以将密度和重置操作放在同一行。 */
    inline_options: bool,
}

impl PageLayout {
    /** 结合实际正文宽度和当前字号选择页面排列方式。 */
    fn resolve(preview: &Preview) -> Self {
        let width = preview.example_width();
        let scale = preview.font_scale.get().max(1.);
        Self {
            width,
            scale,
            split: width >= 760. * scale,
            inline_options: width >= 450. * scale,
        }
    }
}

/** 展示当前组合示例及其讲解和控件链接。 */
pub(super) fn content(ui: &mut Ui, preview: &Preview) {
    let state = preview.clone();
    ui.view(move |ui| {
        let language = usize::from(state.locale.get() == Locale::ZhHans);
        let index = state.browser.index();
        let example = &EXAMPLES[index];
        let compact = state.browser.compact.get();
        let density = if compact {
            Density::Compact
        } else {
            Density::Comfortable
        };
        let layout = PageLayout::resolve(&state);
        let PageLayout { width, split, .. } = layout;
        let key = format!("{}-{}", example.id, state.browser.revision.get());
        ui.column().gap(12.).content(|ui| {
            navigation(ui, &state, index, language, layout);
            ui.key(&key, |ui| {
                ui.column().test_tag(key.clone()).gap(14.).content(|ui| {
                    let reading = source::Reader::new(ui);
                    let body = if split { (width - 16.) * 0.51 } else { width };
                    ui.row()
                        .align(CrossAxisAlignment::Start)
                        .gap(16.)
                        .content(|ui| {
                            ui.column()
                                .width(body)
                                .flex_shrink(0.)
                                .gap(12.)
                                .content(|ui| {
                                    live(ui, &state, example, language, density, layout);
                                    if !split {
                                        reading.shortcuts(ui, &state);
                                    }
                                    notes(ui, &state, example, language);
                                    related(ui, &state, example, body);
                                });
                            if split {
                                reading.inspector(ui, &state, example, width - 16. - body);
                            }
                        });
                    reading.dialog(ui, &state, example);
                });
            });
        });
    })
    .test_tag("example_body");
}

/** 宽屏直接选案例，窄屏把同一份索引交给带图标的选择框。每种尺寸只显示一种导航。 */
fn navigation(ui: &mut Ui, preview: &Preview, index: usize, language: usize, layout: PageLayout) {
    let PageLayout {
        width,
        scale,
        split,
        inline_options,
    } = layout;
    ui.row()
        .gap(crate::dimensions::SPACE_SMALL)
        .align(CrossAxisAlignment::Center)
        .content(|ui| {
            ui.icon(minecraftui::MinecraftIcons::BLOCKS)
                .size((22., 22.));
            ui.text(preview.text("combo_title"))
                .font_size(if width < 260. * scale { 19. } else { 23. })
                .wrap(true);
            if inline_options {
                ui.row()
                    .width(if language == 0 {
                        265. * scale
                    } else {
                        228. * scale
                    })
                    .gap(8.)
                    .align(CrossAxisAlignment::Center)
                    .content(|ui| options(ui, preview, width < 505. * scale && language == 0));
            } else {
                ui.text(format!("{:02} / {:02}", index + 1, EXAMPLES.len()))
                    .font_size(14.)
                    .width(Length::Auto)
                    .color(0xffa5df87);
            }
        });
    if split {
        directory(ui, preview, language, index);
        return;
    }
    ui.row()
        .gap(5.)
        .align(CrossAxisAlignment::Center)
        .content(|ui| {
            step_button(
                ui,
                preview,
                "chevron-left",
                "combo_prev",
                index + EXAMPLES.len() - 1,
            );
            let picker = ui
                .select()
                .test_tag("example")
                .height(44.)
                .label(preview.text("combo_choose"))
                .options(
                    EXAMPLES
                        .iter()
                        .map(|ex| {
                            MinecraftSelectOption::new(ex.id, ex.names[language]).icon(ex.icon)
                        })
                        .collect::<Vec<_>>(),
                )
                .bind_value(&preview.browser.selected);
            if width > 315. * scale {
                picker.leading_icon(EXAMPLES[index].icon).icon_size(18.);
            }
            step_button(ui, preview, "chevron-right", "combo_next", index + 1);
        });
}

/** 操作示例和调整页面密度是两件事。布局偏好独立保存，恢复示例不会重置此选项。 */
fn options(ui: &mut Ui, preview: &Preview, short: bool) {
    ui.checkbox()
        .test_tag("compact")
        .text(preview.text(if short {
            "combo_compact_brief"
        } else {
            "combo_compact"
        }))
        .accessibility_label(preview.text("combo_compact"))
        .indicator_size(20.)
        .frame(false)
        .font_size(14.)
        .bind_checked(&preview.browser.compact);
    let revision = preview.browser.revision.clone();
    let page = preview.nav.state();
    let notifications = preview.browser.selected_id() == "notifications";
    let scale = preview.font_scale.get().max(1.);
    ui.button(preview.text("combo_reset_short"))
        .icon("redo")
        .icon_size(16.)
        .test_tag("reset-example")
        .width(if short { 86. * scale } else { 94. * scale })
        .height(40.)
        .font_size(14.)
        .accessibility_label(preview.text("combo_reset"))
        .on_activate(move |_| {
            if notifications {
                notifications::reset(&page);
            }
            revision.set(revision.peek().wrapping_add(1));
        });
}

/** 构建切换到相邻示例的操作按钮。 */
fn step_button(
    ui: &mut Ui,
    preview: &Preview,
    icon: &'static str,
    title: &'static str,
    index: usize,
) {
    let browser = preview.browser.clone();
    ui.icon_button()
        .icon(icon)
        .icon_size(18.)
        .size((40., 42.))
        .variant(MinecraftButtonVariant::Secondary)
        .test_tag(title)
        .accessibility_label(preview.text(title))
        .on_activate(move |_| browser.choose(index));
}

/** 只在示例身份改变或重置时替换预览，阅读源码和改变密度保留原来的交互状态。 */
fn live(
    ui: &mut Ui,
    preview: &Preview,
    example: &'static Example,
    language: usize,
    density: Density,
    layout: PageLayout,
) {
    let mut panel = ui.panel().gap(12.);
    if layout.split {
        panel = panel.header(move |ui| {
            ui.row()
                .gap(8.)
                .align(CrossAxisAlignment::Center)
                .content(|ui| {
                    ui.icon(example.icon).size((20., 20.));
                    ui.text(example.names[language]).font_size(19.).wrap(true);
                });
        });
    } else if !layout.inline_options {
        let state = preview.clone();
        let short = layout.width < 285. * layout.scale
            && (language == 0 || layout.width < 222. * layout.scale);
        panel = panel.footer(move |ui| {
            ui.row()
                .gap(6.)
                .align(CrossAxisAlignment::Center)
                .content(|ui| options(ui, &state, short));
        });
    }
    panel.content(move |ui| {
        ui.text(example.instructions[language])
            .font_size(15.)
            .color(0xffd0d1d4)
            .wrap(true);
        ui.view(move |ui| (example.render)(ui, language == 1, density))
            .test_tag("live-view");
    });
}

/** 源码与组成控件放在可交互区域之外，点击说明不会打断示例。 */
fn notes(ui: &mut Ui, preview: &Preview, example: &'static Example, language: usize) {
    ui.column().gap(6.).content(|ui| {
        ui.text(preview.text("combo_hint_title"))
            .font_size(16.)
            .color(0xffa5df87);
        ui.text(example.concepts[language])
            .font_size(15.)
            .wrap(true);
    });
}

/** 列出当前示例使用的控件并提供详情入口。 */
fn related(ui: &mut Ui, preview: &Preview, example: &'static Example, width: f32) {
    ui.column().gap(6.).content(|ui| {
        ui.text(preview.text("combo_components"))
            .font_size(15.)
            .color(0xffd0d1d4);
        let scale = preview.font_scale.get().max(1.);
        let locale = preview.locale.get();
        let widest = example
            .components
            .iter()
            .filter_map(|key| catalog::find(key))
            .map(|page| {
                preview
                    .text_metrics
                    .measure(page.label(locale), 14. * scale, f32::INFINITY)
                    .width()
                    + 42.
            })
            .fold(100., f32::max);
        let available = ((width + 6.) / (widest + 6.))
            .floor()
            .clamp(1., example.components.len() as f32) as usize;
        let rows = example.components.len().div_ceil(available);
        let columns = example.components.len().div_ceil(rows);
        ui.row().gap(6.).wrap(true).content(|ui| {
            for &name in example.components {
                let Some(page) = catalog::find(name) else {
                    continue;
                };
                let state = preview.clone();
                ui.key(name, |ui| {
                    ui.button(page.label(state.locale.get()).to_owned())
                        .icon(page.icon)
                        .icon_size(16.)
                        .font_size(crate::dimensions::FONT_BODY)
                        .height(40.)
                        .width(Length::Percent(100. / columns as f32))
                        .test_tag(format!("related-{name}"))
                        .on_activate(move |_| {
                            state.detail(name);
                        });
                });
            }
        });
    });
}

/** 案例是单选组。图标、文字和整行共用一个目标，键盘与辅助功能都能读到当前选择。 */
fn directory(ui: &mut Ui, preview: &Preview, language: usize, index: usize) {
    ui.row()
        .gap(4.)
        .wrap(true)
        .test_tag("case-grid")
        .content(|ui| {
            for (position, item) in EXAMPLES.iter().enumerate() {
                let browser = preview.browser.clone();
                let active = index == position;
                ui.key(item.id, |ui| {
                    ui.row()
                        .gap(8.)
                        .padding((10., 0.))
                        .align(CrossAxisAlignment::Center)
                        .width(Length::Percent(20.))
                        .height(44.)
                        .test_tag(format!("pick-{}", item.id))
                        .accessibility_label(item.names[language])
                        .toggle_role(minecraftui::SemanticRole::Radio, active)
                        .background_color(if active { 0xff3c8527 } else { 0xff313233 })
                        .hover_color(Some(0x20ffffff))
                        .on_activate(move |_| browser.choose(position))
                        .content(|ui| {
                            ui.icon(item.icon).size((18., 18.)).decorative(true);
                            ui.text(item.names[language])
                                .font_size(15.)
                                .decorative(true);
                        });
                });
            }
        });
}

/** 从基础控件页直接进入使用该控件的组合，用同一份索引保证链接有效。 */
pub(super) fn examples_for(ui: &mut Ui, preview: &Preview, component: &'static str) {
    let matching: Vec<_> = EXAMPLES
        .iter()
        .enumerate()
        .filter(|(_, item)| item.components.contains(&component))
        .collect();
    if matching.is_empty() {
        return;
    }
    let language = usize::from(preview.locale.get() == Locale::ZhHans);
    ui.column().gap(8.).content(|ui| {
        ui.text(preview.text("showcase_related"))
            .font_size(16.)
            .wrap(true);
        ui.row().gap(6.).wrap(true).content(|ui| {
            for (index, item) in matching {
                let state = preview.clone();
                ui.key(item.id, |ui| {
                    ui.button(item.names[language])
                        .width(Length::Auto)
                        .min_width(128.)
                        .height(40.)
                        .font_size(14.)
                        .test_tag(format!("view-{}", item.id))
                        .icon(item.icon)
                        .icon_size(16.)
                        .on_activate(move |_| {
                            state.browser.choose(index);
                            if state.nav.previous().as_deref() == Some(ID) {
                                state.nav.pop();
                            } else {
                                state.detail(ID);
                            }
                        });
                });
            }
        });
    });
}

pub(super) use source::rust_code;

/** 仅在生成文档的测试中读取页面已经编译的用法和 View 源码。 */
#[cfg(test)]
pub(super) fn documented_views() -> Vec<serde_json::Value> {
    EXAMPLES.iter().map(|example|serde_json::json!({
        "id":example.id,"names":example.names,"instructions":example.instructions,"concepts":example.concepts,
        "controls":example.components,"usage":example.usage,"source":example.source,"path":example.path
    })).collect()
}

/** 验证组合示例的页面链接和双语显示。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 检查示例链接指向现有页面且两种语言均可绘制。 */
    #[test]
    fn examples_link_to_live_pages_and_paint_in_both_languages() {
        for example in EXAMPLES {
            assert!(
                minecraftui::MinecraftIconSet::from_name(example.icon).contains(example.icon),
                "{}",
                example.icon
            );
            assert!(
                example
                    .components
                    .iter()
                    .all(|key| catalog::find(key).is_some()),
                "{}",
                example.id
            );
            for (zh, width) in [(true, 300.0), (false, 820.0)] {
                let mut ui = Ui::new();
                (example.render)(&mut ui, zh, Density::Compact);
                let mut scene = ui.mount();
                scene.layout(minecraftui::Bounds {
                    width,
                    height: 900.,
                    ..Default::default()
                });
                scene.tick(16);
                let mut commands = vec![];
                scene.paint(&mut commands);
                assert!(!commands.is_empty(), "{}", example.id);
            }
        }
    }
}
