//! 各平台侧栏与组件总览共用的组件顺序。

use minecraftui::{
    Binding, MinecraftIconSet, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftSidebarGroup, Ui,
};

use super::{
    OVERVIEW, Preview, TOP_HEIGHT, WIDE,
    catalog::{self, ComponentPage, Group},
    page::ICON_OVERVIEW,
};

pub(super) fn navigation(ui: &mut Ui, preview: &Preview, compact: bool) {
    let (width, height) = preview.viewport_size.get();
    // 窄屏展开时缩小标签，保留图标和完整的常用导航名称。
    let font_size = if width < 520.0 {
        12.0
    } else if width < WIDE {
        14.0
    } else {
        16.0
    };
    let groups = Group::ALL
        .into_iter()
        .map(|group| {
            let items = catalog::pages(group)
                .map(|page| {
                    MinecraftListItem::new(page.name, page_label(preview, page))
                        .font_size(font_size)
                        .icon(MinecraftIconSet::Normal, page.icon)
                })
                .collect();
            MinecraftSidebarGroup::new(group.key(), preview.text(group.key()), items)
        })
        .collect();
    let state = preview.clone();
    ui.minecraft_sidebar("navigation")
        .items(
            [
                (OVERVIEW, "overview_navigation", "grid"),
                (ICON_OVERVIEW, "icon_overview_navigation", "star"),
            ]
            .map(|(id, label, icon)| {
                MinecraftListItem::new(id, preview.text(label))
                    .font_size(font_size)
                    .icon(MinecraftIconSet::Normal, icon)
            })
            .into(),
        )
        .groups(groups)
        .compact(compact)
        .selection_style(MinecraftListSelectionStyle::LeadingAccent)
        .viewport_height((height - TOP_HEIGHT).max(0.0))
        .bind_scroll_offset(preview.sidebar_scroll.clone())
        .bind_selection(preview.page.clone())
        .on_change(move |event| state.navigate(&event.value));
}

pub(super) fn page_label(preview: &Preview, page: &'static ComponentPage) -> Binding<String> {
    let locale = preview.locale.clone();
    Binding::derive(move || page.label(locale.get()).to_owned())
}
