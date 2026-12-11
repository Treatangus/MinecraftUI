//! 图标总览的筛选和网格。

use minecraftui::{MinecraftIconSet, Signal, Ui};

use super::{Preview, page::text_lines, pages::basic::icon::pixel_icons};

pub(in crate::showcase) fn icon_overview(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_panel("pixel_icons")
        .title(preview.text("icon_pixel_sizes"))
        .content(pixel_icons);
    let search = Signal::new(String::new());
    ui.minecraft_text_field("filter")
        .bind_text(search.clone())
        .placeholder(preview.text("icon_search"));
    let state = preview.clone();
    ui.scope("filtered_icons", move |ui| {
        let query = search.get().trim().to_ascii_lowercase();
        let columns = ((state.example_width() - 28.0) / 142.0)
            .floor()
            .clamp(2.0, 8.0) as usize;
        let label_width = (state.example_width() - 40.0) / columns as f32 - 8.0;
        let mut found = false;
        for (key, prefix, set) in [
            ("icon_group_normal", "mc-", MinecraftIconSet::Normal),
            ("icon_group_key", "mc-key-", MinecraftIconSet::Key),
            ("icon_group_color", "mc-x-", MinecraftIconSet::Color),
        ] {
            let names: Vec<_> = set
                .names()
                .map(|name| format!("{prefix}{name}"))
                .filter(|name| query.is_empty() || name.contains(&query))
                .collect();
            if names.is_empty() {
                continue;
            }
            found = true;
            ui.minecraft_panel(key)
                .title(state.text(key))
                .gap(10.0)
                .content(move |ui| {
                    for row in names.chunks(columns) {
                        ui.row(&row[0]).gap(8.0).content(|ui| {
                            for name in row {
                                ui.column(name).gap(2.0).content(|ui| {
                                    ui.minecraft_named_icon("preview", name.clone())
                                        .height(32.0)
                                        .icon_size(24.0);
                                    ui.column("name").content(|ui| {
                                        text_lines(ui, name, label_width, 13.0, false);
                                    });
                                });
                            }
                            // 末行保持与完整行相同的列宽。
                            for empty in row.len()..columns {
                                ui.minecraft_spacer(format!("empty_{empty}")).height(32.0);
                            }
                        });
                    }
                });
        }
        if !found {
            ui.minecraft_text("empty").text(state.text("icon_empty"));
        }
    });
}
