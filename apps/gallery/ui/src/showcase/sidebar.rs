//! 各平台侧栏与组件总览共用的组件顺序。

use minecraftui::{
    Binding, Length, MinecraftIconSet, MinecraftListItem, MinecraftSidebar, MinecraftSidebarGroup,
    MinecraftTheme, Ui,
};

use super::{
    OVERVIEW, Preview, WIDE,
    catalog::{self, ComponentPage, Group},
    page::ICON_OVERVIEW,
    sidebar_settings,
};

pub(super) fn navigation(ui: &mut Ui, preview: &Preview, compact: bool) {
    let (width, _) = preview.viewport_size.get();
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
    let sidebar = || {
        let state = preview.clone();
        let appearance = &preview.sidebar_appearance;
        MinecraftSidebar::new()
            .compact(compact)
            .compact_labels(appearance.labels.get())
            .style(appearance.style())
            .selection_style(appearance.selection_style())
            .icon_size(f32::from(appearance.icon_size.get()))
            .icon_selection_trail(appearance.trail.get())
            .bind_selection(preview.page.clone())
            .on_change(move |event| state.navigate(&event.value))
    };
    let navigation = sidebar()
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
        .bind_scroll_offset(preview.sidebar_scroll.clone());
    let settings = sidebar().items(vec![
        MinecraftListItem::new(sidebar_settings::ID, preview.text("settings_title"))
            .font_size(font_size)
            .icon(MinecraftIconSet::Normal, "settings"),
    ]);
    // 只有分类区域参与滚动，底部设置入口和主导航共享选中状态。
    ui.column("sidebar").height(Length::Fill).content(|ui| {
        ui.component("navigation", navigation).height(Length::Fill);
        ui.minecraft_divider("settings_edge")
            .color(MinecraftTheme::default().group_light);
        ui.component("settings", settings);
    });
}

pub(super) fn page_label(preview: &Preview, page: &'static ComponentPage) -> Binding<String> {
    let locale = preview.locale.clone();
    Binding::derive(move || page.label(locale.get()).to_owned())
}
