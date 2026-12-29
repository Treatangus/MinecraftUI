/*! 图标总览的筛选和网格。 */

use minecraftui::{MinecraftIconSet, Ui};

use super::{Preview, page::text_lines, pages::basic::icon::pixel_icons};

/** 展示内置图标及其名称。 */
pub(in crate::showcase) fn icon_overview(ui: &mut Ui, preview: &Preview) {
    ui.panel()
        .title(preview.text("icon_pixel_sizes"))
        .content(pixel_icons);
    let search = ui.state(String::new());
    ui.text_field()
        .leading_icon("mc-magnifying-glass")
        .clearable(true)
        .bind_text(&search)
        .placeholder(preview.text("icon_search"));
    let state = preview.clone();
    ui.view(move |ui| {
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
            ui.key(format!("panel:{}", key), |ui| {
                ui.panel()
                    .title(state.text(key))
                    .gap(10.0)
                    .content(move |ui| {
                        for row in names.chunks(columns) {
                            ui.key(format!("row:{}", row[0]), |ui| {
                                ui.row().gap(8.0).content(|ui| {
                                    for name in row {
                                        ui.key(format!("column:{}", name), |ui| {
                                            ui.column().gap(2.0).content(|ui| {
                                                ui.icon(name.clone()).height(32.0).icon_size(24.0);
                                                ui.column().content(|ui| {
                                                    text_lines(ui, name, label_width, 13.0, false);
                                                });
                                            });
                                        });
                                    }
                                    /* 末行保持与完整行相同的列宽。 */
                                    for empty in row.len()..columns {
                                        ui.key(format!("empty_{empty}"), |ui| {
                                            ui.spacer().height(32.0);
                                        });
                                    }
                                });
                            });
                        }
                    });
            });
        }
        if !found {
            ui.text(state.text("icon_empty"));
        }
    });
}
