/*! 各平台侧栏与组件总览共用的组件顺序。 */

use std::cell::Cell;

use minecraftui::{
    Binding, Length, Locale, MinecraftIconSet, MinecraftListItem, MinecraftListStyle,
    MinecraftSidebar, MinecraftSidebarGroup, MinecraftTheme, Ui,
};

use super::{
    OVERVIEW, Preview, WIDE,
    catalog::{self, ComponentPage, Group},
    page::ICON_OVERVIEW,
    sidebar_settings,
};

/** 决定侧栏文字测量能否复用的语言、尺寸和外观参数。 */
#[derive(Clone, Copy, PartialEq)]
struct WidthKey {
    /** 决定测量文案的界面语言。 */
    locale: Locale,
    /** 用于侧栏标签测量的基准字号。 */
    font_size: f32,
    /** 系统字号的缩放倍率。 */
    scale: f32,
    /** 导航图标的逻辑边长。 */
    icon_size: u8,
    /** 是否按紧凑样式排版。 */
    compact: bool,
    /** 是否同时显示导航文字。 */
    labels: bool,
    /** 影响侧栏边距与装饰的列表预设。 */
    style: MinecraftListStyle,
}

/** 总览和示例页会反复读取正文宽度，只有文字或图标尺寸变化才重新测量。 */
#[derive(Default)]
pub(super) struct WidthCache(
    /** 最近一次有效的尺寸参数及其测量结果。 */ Cell<Option<(WidthKey, f32)>>,
);

impl WidthCache {
    /** 命中相同参数时返回已有侧栏宽度，否则根据当前文字和图标重新计算。 */
    pub(super) fn width(&self, preview: &Preview, compact: bool) -> f32 {
        let appearance = &preview.sidebar_appearance;
        let key = WidthKey {
            locale: preview.locale.get(),
            font_size: label_size(preview.viewport_size.get().0),
            scale: preview.font_scale.get(),
            icon_size: appearance.icon_size.get(),
            compact,
            labels: compact && appearance.labels.get(),
            style: appearance.style(),
        };
        if let Some((previous, width)) = self.0.get()
            && previous == key
        {
            return width;
        }
        let width = if compact {
            MinecraftSidebar::new()
                .compact(true)
                .compact_labels(key.labels)
                .style(key.style)
                .icon_size(f32::from(key.icon_size))
                .measured_width_at_scale(&preview.text_metrics, key.scale)
        } else {
            sections(preview, key.font_size)
                .iter()
                .map(|section| section.measured_width_at_scale(&preview.text_metrics, key.scale))
                .fold(0.0, f32::max)
        };
        self.0.set(Some((key, width)));
        width
    }
}

/** 根据侧栏宽度选择标签字号。 */
fn label_size(width: f32) -> f32 {
    /* 窄屏展开时缩小标签，保留图标和完整的常用导航名称。 */
    if width < 520.0 {
        12.0
    } else if width < WIDE {
        14.0
    } else {
        16.0
    }
}

/** 为展示页生成两个侧栏分组。 */
fn sections(preview: &Preview, font_size: f32) -> [MinecraftSidebar; 2] {
    let compact_title = |id: &str| {
        let key = format!("{id}.compact");
        let locale = preview.locale.clone();
        Binding::derive(move || {
            crate::locales::messages()
                .message(locale.get(), &key)
                .to_owned()
        })
    };
    let groups = Group::ALL
        .into_iter()
        .map(|group| {
            let items = catalog::pages(group)
                .map(|page| {
                    MinecraftListItem::new(page.name, page_label(preview, page))
                        .short_label(compact_title(page.name))
                        .font_size(font_size)
                        .icon(MinecraftIconSet::Normal, page.icon)
                })
                .collect();
            MinecraftSidebarGroup::new(group.key(), preview.text(group.key()), items)
        })
        .collect();
    let size = f32::from(preview.sidebar_appearance.icon_size.get());
    let style = preview.sidebar_appearance.style();
    let sidebar = || MinecraftSidebar::new().icon_size(size).style(style);
    let navigation = sidebar()
        .items(
            [
                (OVERVIEW, "overview_navigation", "grid"),
                (ICON_OVERVIEW, "icon_overview_navigation", "star"),
                (super::combinations::ID, "combinations", "blocks"),
            ]
            .map(|(id, label, icon)| {
                MinecraftListItem::new(id, preview.text(label))
                    .short_label(compact_title(label))
                    .font_size(font_size)
                    .icon(MinecraftIconSet::Normal, icon)
            })
            .into(),
        )
        .groups(groups);
    let settings = sidebar().items(vec![
        MinecraftListItem::new(sidebar_settings::ID, preview.text("settings_title"))
            .short_label(compact_title("settings_title"))
            .font_size(font_size)
            .icon(MinecraftIconSet::Normal, "settings"),
    ]);
    [navigation, settings]
}

/** 构建紧凑或完整模式的页面导航。 */
pub(super) fn navigation(ui: &mut Ui, preview: &Preview, compact: bool) {
    let font_size = label_size(preview.viewport_size.get().0);
    let selected = minecraftui::Signal::new(preview.nav.current());
    let [navigation, settings] = sections(preview, font_size).map(|section| {
        let state = preview.clone();
        let appearance = &preview.sidebar_appearance;
        section
            .compact(compact)
            .compact_labels(appearance.labels.get())
            .selection_style(appearance.selection_style())
            .icon_selection_trail(appearance.trail.get())
            .bind_selection(&selected)
            .on_activate(move |event| state.navigate(&event.value))
    });
    let navigation = navigation.bind_scroll_offset(&preview.sidebar_scroll);
    /* 只有分类区域参与滚动，底部设置入口和主导航共享选中状态。 */
    let column = ui.column().height(Length::Fill);
    let column = if preview.navigation_only.get() {
        let expanded = preview.navigation_only.clone();
        column.on_back(move || expanded.set(false))
    } else {
        column
    };
    column.content(|ui| {
        ui.component(navigation).height(Length::Fill);
        if preview.sidebar_appearance.style() == MinecraftListStyle::Flat {
            ui.divider().color(MinecraftTheme::default().group_light);
        }
        ui.component(settings);
    });
}

/** 按当前语言提供组件页的导航标签。 */
pub(super) fn page_label(preview: &Preview, page: &'static ComponentPage) -> Binding<String> {
    let locale = preview.locale.clone();
    Binding::derive(move || page.label(locale.get()).to_owned())
}
