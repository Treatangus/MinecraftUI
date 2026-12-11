//! 布局的顶部、底部和停靠侧区示例。

use minecraftui::{Binding, MinecraftAppbar, Ui};

use super::example_support::{demo_heading, demo_width, wrapped_label};
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftLayout",
    group: Group::Layout,
    icon: "grid",
    supports_disabling: false,
    render: layout,
    properties: &[
        "appbar",
        "viewport_height",
        "top_height",
        "bottom_height",
        "start_width",
        "end_width",
        "top",
        "bottom",
        "start",
        "end",
        "content",
    ],
    events: &[],
    dsl: r#"
ui.minecraft_layout("screen")
    .viewport_height(540.0)
    .appbar("top", MinecraftAppbar::new().title("Worlds"))
    .bottom_height(32.0)
    .bottom(|ui| { ui.minecraft_text("status").text("Ready"); })
    .content(|ui| { ui.minecraft_text("screen_name").text("World list"); });
"#,
};

fn layout(ui: &mut Ui, preview: &Preview) {
    demo_heading(ui, preview, "layout_basic_demo");
    layout_preview(ui, preview, "basic", false);
    demo_heading(ui, preview, "layout_docked_demo");
    layout_preview(ui, preview, "docked", true);
}

fn layout_preview(ui: &mut Ui, preview: &Preview, id: &str, docked: bool) {
    const TOP: f32 = 40.0;
    const BODY: f32 = 104.0;
    const BOTTOM: f32 = 32.0;
    let width = demo_width(preview);
    let side_width = if docked && width >= 232.0 {
        (width * 0.26).clamp(68.0, 116.0)
    } else {
        0.0
    };
    // 固定区域与主体共用总高度，窄屏把侧区标签移进正文。
    let (main, bottom) = (preview.clone(), preview.clone());
    let heading = preview.text("layout_region_title");
    let mut sample = ui
        .minecraft_layout(id)
        .viewport_height(TOP + BODY + BOTTOM)
        .bottom_height(BOTTOM)
        .bottom(move |ui| layout_band(ui, bottom.text("layout_region_status"), BOTTOM))
        .content(move |ui| {
            ui.minecraft_app("main_surface")
                .height(BODY)
                .background(0xff48494a)
                .content({
                    let main = main.clone();
                    move |ui| {
                        ui.column("body").padding(8.0).gap(4.0).content(|ui| {
                            if docked && side_width == 0.0 {
                                ui.minecraft_text("navigation")
                                    .text(main.text("navigation"))
                                    .font_size(12.0)
                                    .height(20.0)
                                    .color(0xffd0d1d4);
                            }
                            ui.minecraft_text("title")
                                .text(main.text("layout_region_main"))
                                .font_size(16.0)
                                .height(22.0);
                            ui.minecraft_text("details")
                                .text(wrapped_label(
                                    main.text("layout_region_details"),
                                    width - side_width - 40.0,
                                    13.0,
                                ))
                                .font_size(13.0)
                                .color(0xffd0d1d4);
                        });
                    }
                });
        });
    if docked {
        sample = sample.appbar("bar", MinecraftAppbar::new().title(heading).height(TOP));
    } else {
        sample = sample
            .top_height(TOP)
            .top(move |ui| layout_band(ui, heading.clone(), TOP));
    }
    if side_width > 0.0 {
        let label = preview.text("navigation");
        sample.start_width(side_width).start(move |ui| {
            ui.minecraft_app("side")
                .height(BODY)
                .background(0xff313233)
                .content({
                    let label = label.clone();
                    move |ui| {
                        ui.minecraft_text("heading")
                            .text(label.clone())
                            .padding(minecraftui::Insets::new(6.0, 4.0, 6.0, 4.0))
                            .font_size(12.0);
                    }
                });
        });
    }
}

fn layout_band(ui: &mut Ui, title: Binding<String>, height: f32) {
    ui.minecraft_app("band")
        .height(height)
        .background(0xff313233)
        .content(move |ui| {
            ui.minecraft_text("label")
                .height(height)
                .padding(minecraftui::Insets::new(8.0, 0.0, 8.0, 0.0))
                .font_size(14.0)
                .text(title.clone());
        });
}
