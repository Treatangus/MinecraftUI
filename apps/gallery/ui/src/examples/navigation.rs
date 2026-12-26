/*! 导航的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 面包屑的最小可运行示例。 */
pub fn breadcrumbs(ui: &mut Ui) {
    ui.breadcrumbs()
        .items(vec![
            MinecraftBreadcrumbItem::new("home", "Home"),
            MinecraftBreadcrumbItem::new("worlds", "Worlds"),
        ])
        .divider("/");
}

/** 按钮选项卡的最小可运行示例。 */
pub fn button_tabs(ui: &mut Ui) {
    ui.button_tabs()
        .title("Inventory")
        .style(MinecraftButtonTabsStyle::Black)
        .icon_size(28.0)
        .items(vec![
            MinecraftTabItem::new("worlds", "Worlds").icon("mc-x-ui-menu-worlds-tab"),
            MinecraftTabItem::new("servers", "Servers").icon("mc-x-ui-menu-server-tab"),
        ])
        .icon_selection_trail(true);
}

/** 折叠面板的最小可运行示例。 */
pub fn expansion_panel(ui: &mut Ui) {
    ui.expansion_panel()
        .title("World options")
        .default_open(true)
        .content(|ui| {
            ui.text("Seed");
        });
}

/** 折叠面板组的最小可运行示例。 */
pub fn expansion_panels(ui: &mut Ui) {
    ui.expansion_panels()
        .multiple(true)
        .panel("general", MinecraftExpansionPanel::new().title("General"))
        .panel("video", MinecraftExpansionPanel::new().title("Video"));
}

/** 列表的最小可运行示例。 */
pub fn list(ui: &mut Ui) {
    ui.list()
        .icon_size(20.0)
        .style(MinecraftListStyle::Flat)
        .divider(MinecraftListDivider::Full)
        .items(vec![
            MinecraftListItem::new("forest", "Forest").icon(MinecraftIconSet::Normal, "world"),
            MinecraftListItem::new("desert", "Desert")
                .icon(MinecraftIconSet::Normal, "star")
                .icon_size(24.0),
        ])
        .default_selection(Some("forest".to_owned()));

    let selected = ui.state("68.0.1".to_owned());
    let label = selected.clone();
    ui.list().divider(MinecraftListDivider::Full).items(vec![
        MinecraftListItem::new("forge", "Forge")
            .leading_icon("cube")
            .description(Binding::derive(move || label.get()))
            .default_expanded(true)
            .expanded_content(move |ui| {
                ui.list()
                    .items(vec![
                        MinecraftListItem::new("68.0.1", "68.0.1"),
                        MinecraftListItem::new("68.0.0", "68.0.0"),
                    ])
                    .bind_selection(&selected);
            }),
    ]);

    let volume = ui.state(65_u8);
    ui.list().items(vec![
        MinecraftListItem::new("music", "Music").footer_content(move |ui| {
            ui.slider().frame(false).bind_value(&volume);
        }),
    ]);
}

/** 列表项的最小可运行示例。 */
pub fn list_item(ui: &mut Ui) {
    ui.list_item("world_forest")
        .title("Forest")
        .description("Survival")
        .leading_icon("world")
        .icon_size(28.0)
        .on_activate(|_| { /* Open world */ });

    ui.list_item("forge")
        .title("Forge")
        .leading_icon("cube")
        .description("Select a version")
        .expanded_content(|ui| {
            ui.list()
                .items(vec![
                    MinecraftListItem::new("stable", "Stable"),
                    MinecraftListItem::new("preview", "Preview"),
                ])
                .default_selection(Some("stable".into()));
        });

    ui.list_item("storage")
        .title("Storage")
        .icon(MinecraftIconSet::Color, "storage")
        .content(|ui| {
            ui.text("Storage  64 / 100 MB").wrap(true);
        })
        .footer_content(|ui| {
            ui.progress().value(64.0).show_value(false);
        });
}

/** 分页的最小可运行示例。 */
pub fn pagination(ui: &mut Ui) {
    ui.pagination()
        .length(12)
        .total_visible(5)
        .show_first_last(true);
}

/** 侧边栏的最小可运行示例。 */
pub fn sidebar(ui: &mut Ui) {
    let selected = ui.state("home".to_owned());
    ui.sidebar()
        .width(Length::Auto)
        .max_width(230.0)
        .display_mode(MinecraftSidebarDisplayMode::IconWithLabel)
        .icon_size(28.0)
        .icon_selection_trail(true)
        .items(vec![
            MinecraftListItem::new("home", "Home")
                .icon(MinecraftIconSet::Color, "mc-x-ui-menu-worlds-tab"),
        ])
        .groups(vec![MinecraftSidebarGroup::new(
            "pages",
            "Pages",
            vec![
                MinecraftListItem::new("icons", "Icons")
                    .icon(MinecraftIconSet::Color, "mc-x-ui-menu-server-tab"),
            ],
        )])
        .style(MinecraftListStyle::Flat)
        .selection_style(MinecraftListSelectionStyle::Fill)
        .height(Length::Auto)
        .max_height(360.0)
        .bind_selection(selected)
        .on_change(|event| println!("{}", event.value));
}

/** 步骤导航的最小可运行示例。 */
pub fn stepper(ui: &mut Ui) {
    ui.stepper().linear(true).items(vec![
        MinecraftStepperItem::new("name", "Name"),
        MinecraftStepperItem::new("mode", "Mode").optional(true),
    ]);
}

/** 选项卡的最小可运行示例。 */
pub fn tabs(ui: &mut Ui) {
    let visible = ui.state(true);
    let read = visible.clone();
    ui.tabs()
        .scrollable(true)
        .icon_size(20.0)
        .items(vec![
            MinecraftTabItem::new("survival", "Survival").icon("mc-world"),
            MinecraftTabItem::new("creative", "Creative")
                .icon("mc-star")
                .closable(true)
                .visible(Binding::derive(move || read.get())),
        ])
        .on_close_request(move |_| {
            visible.set(false);
        })
        .content(|id, ui| {
            ui.text(id);
        });
}
