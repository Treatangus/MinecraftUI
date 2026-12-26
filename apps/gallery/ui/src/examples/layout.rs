/*! 布局与滚动的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 应用容器的最小可运行示例。 */
pub fn app(ui: &mut Ui) {
    ui.app().background(0xff242425_u32).content(|ui| {
        ui.text("Worlds");
    });
}

/** 应用栏的最小可运行示例。 */
pub fn app_bar(ui: &mut Ui) {
    ui.app_bar()
        .title("Editor")
        .height(48.0)
        .fixed(false)
        .leading_content(|ui| {
            ui.app_bar_icon().icon("chevron-left").tip("Back");
        })
        .right_width(64.0)
        .actions(|ui| {
            ui.app_bar_button().text("Done");
        });
}

/** 顶栏按钮的最小可运行示例。 */
pub fn app_bar_button(ui: &mut Ui) {
    ui.app_bar_button()
        .text("Social")
        .icon("friends")
        .icon_size(20.0)
        .tip("Open social features")
        .on_activate(|_| { /* Save */ });
}

/** 顶栏图标按钮的最小可运行示例。 */
pub fn app_bar_icon(ui: &mut Ui) {
    ui.app_bar_icon()
        .icon("menu")
        .icon_size(24.0)
        .tip("Open navigation")
        .on_activate(|_| { /* Toggle navigation */ });
}

/** 栅格列的最小可运行示例。 */
pub fn grid_column(ui: &mut Ui) {
    let col = MinecraftGridColumn::new()
        .cols(12)
        .cols_at(MinecraftGridBreakpoint::Sm, 6);
    ui.grid_row().column(col, |ui| {
        ui.text("Half width on larger screens");
    });
}

/** 容器的最小可运行示例。 */
pub fn container(ui: &mut Ui) {
    ui.container().fluid(true).gap(8.0).content(|ui| {
        ui.text("Forest");
    });
}

/** 抽屉的最小可运行示例。 */
pub fn drawer(ui: &mut Ui) {
    let open = ui.state(false);
    let show = open.clone();
    ui.button("Open drawer").on_activate(move |_| {
        show.set(true);
    });
    ui.drawer()
        .bind_open(&open)
        .mode(MinecraftDrawerMode::Temporary)
        .location(MinecraftOverlayLocation::Start)
        .drawer_size(240.0)
        .content(|ui| {
            ui.text("Worlds");
        });
}

/** 标题栏的最小可运行示例。 */
pub fn header(ui: &mut Ui) {
    ui.header()
        .title("World settings")
        .side_width(48.0)
        .left(|ui| {
            ui.app_bar_icon().icon("chevron-left");
        });
}

/** 应用布局的最小可运行示例。 */
pub fn layout(ui: &mut Ui) {
    ui.layout()
        .size((Length::Fill, Length::Fill))
        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
        .app_bar(MinecraftAppBar::new().title("Settings"))
        .start(|ui| {
            ui.sidebar()
                .width(Length::Auto)
                .max_width(220.0)
                .items(vec![MinecraftListItem::new("audio", "Audio")]);
        })
        .bottom(|ui| {
            ui.text("Ready");
        })
        .content(|ui| {
            ui.text("Volume");
        });
}

/** 主体区域的最小可运行示例。 */
pub fn main(ui: &mut Ui) {
    ui.main()
        .height(320.0)
        .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
        .gap(8.0)
        .content(|ui| {
            ui.text("World seed");
        });
}

/** 面板的最小可运行示例。 */
pub fn panel(ui: &mut Ui) {
    ui.column().gap(0.0).content(|ui| {
        ui.panel().content(|ui| {
            ui.text("Survival");
        });
        ui.panel().content(|ui| {
            ui.text("Normal");
        });
    });

    /* 面板贴合其他区域时也保留独立边框。 */
    ui.panel()
        .border_collapse(BorderCollapse::Separate)
        .title("World settings")
        .subtitle("Local world")
        .content(|ui| {
            ui.text("Seed: 42");
        });
}

/** 栅格行的最小可运行示例。 */
pub fn grid_row(ui: &mut Ui) {
    ui.grid_row()
        .no_gutters(true)
        .column(MinecraftGridColumn::new().cols(6), |ui| {
            ui.text("Forest");
        })
        .column(MinecraftGridColumn::new().cols(6), |ui| {
            ui.text("Desert");
        });
}

/** 滚动视图的最小可运行示例。 */
pub fn scroll_view(ui: &mut Ui) {
    ui.scroll_view()
        .height(Length::Auto)
        .max_height(320.0)
        .scrollbar(MinecraftScrollbarMode::Auto)
        .scrollbar_placement(MinecraftScrollbarPlacement::OverlayWithTrack)
        .gap(6.0)
        .content(|ui| {
            ui.text_field().placeholder("World name");
            for index in 0..12 {
                ui.key(index, |ui| {
                    ui.text(format!("Row {index}"));
                });
            }
        });
}

/** 虚拟滚动的最小可运行示例。 */
pub fn virtual_scroll(ui: &mut Ui) {
    let scroll = ui.saveable_scroll("worlds");
    ui.virtual_scroll(1_000, 44.0, |ui, index| {
        ui.list_item(index.to_string())
            .title(format!("World {}", index + 1));
    })
    .item_key(|index| format!("world-{index}"))
    .controller(&scroll)
    .height(340.0)
    .scrollbar_placement(MinecraftScrollbarPlacement::Overlay)
    .overscan(4);
}

/** 设置分区的最小可运行示例。 */
pub fn section(ui: &mut Ui) {
    ui.section().title("Audio").content(|ui| {
        let music = ui.state(50_u8);
        ui.text("Music");
        ui.slider().range(0..=100).bind_value(music);
    });
}

/** 留白的最小可运行示例。 */
pub fn spacer(ui: &mut Ui) {
    ui.text("General");
    ui.spacer().height(24.0);
    ui.text("Advanced");
}
