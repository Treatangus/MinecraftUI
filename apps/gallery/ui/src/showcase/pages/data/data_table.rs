//! 数据表格的交互、加载状态和服务端分页示例。

use minecraftui::{
    Binding, MinecraftDataColumn, MinecraftDataLoadingHeight, MinecraftDataRow,
    MinecraftDataSortOrder, MinecraftDataTableMode, MinecraftDataTableOptions, Signal, Ui,
};

use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftDataTable",
    group: Group::Data,
    icon: "filter-fill",
    supports_disabling: true,
    render: data_table,
    properties: &[
        "columns",
        "rows",
        "mode",
        "items_length",
        "bind_options",
        "show_select",
        "multi_sort",
        "loading",
        "loading_height",
        "bind_selection",
        "disabled",
        "items_per_page_text",
        "items_per_page_options",
        "loading_auto_height",
        "no_data_text",
        "loading_text",
        "no_data_content",
        "loading_content",
    ],
    events: &[
        "on_options_change(FnMut(ValueChange<MinecraftDataTableOptions>))",
        "on_selection_change(FnMut(ValueChange<Vec<String>>))",
    ],
    dsl: r#"
ui.minecraft_data_table("inventory")
    .columns(vec![MinecraftDataColumn::new("name", "Item")])
    .rows(vec![MinecraftDataRow::new("oak").cell("name", "Oak")])
    .show_select(true);
"#,
};

fn data_table(ui: &mut Ui, preview: &Preview) {
    let loading = Signal::new(false);
    let toggle = loading.clone();
    let empty = Signal::new(false);
    let toggle_empty = empty.clone();
    let content = preview.clone();
    let options = Signal::new(MinecraftDataTableOptions {
        items_per_page: 3,
        ..Default::default()
    });
    ui.scope("data", move |ui| {
        let rows: Vec<_> = (!empty.get())
            .then(|| {
                [
                    "scroll_one",
                    "scroll_two",
                    "scroll_three",
                    "scroll_four",
                    "scroll_five",
                ]
                .into_iter()
                .enumerate()
                .map(|(index, key)| {
                    MinecraftDataRow::new(key)
                        .cell("biome", content.text(key).get())
                        .cell("count", 16 * (index as i32 + 1))
                })
                .collect()
            })
            .unwrap_or_default();
        ui.minecraft_data_table("rows")
            .columns(vec![
                MinecraftDataColumn::new("biome", content.text("biome")),
                MinecraftDataColumn::new("count", content.text("item_count")).width(105.0),
            ])
            .rows(rows)
            .show_select(true)
            .multi_sort(true)
            .items_per_page_options(vec![3, 5])
            .bind_options(options.clone())
            .disabled(content.disabled())
            .no_data_text(content.text("empty"))
            .loading_text(content.text("loading"))
            .items_per_page_text(content.text("rows_per_page"))
            .loading(Binding::derive({
                let loading = loading.clone();
                move || loading.get()
            }));
    });
    ui.row("states").gap(6.0).content(|ui| {
        ui.minecraft_button("loading")
            .text(preview.text("toggle_animation"))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                toggle.set(!toggle.peek());
            });
        ui.minecraft_button("empty")
            .text(preview.text("toggle_empty"))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                toggle_empty.set(!toggle_empty.peek());
            });
    });
    ui.minecraft_text("empty_title")
        .text(preview.text("table_empty"))
        .font_size(17.0);
    ui.minecraft_data_table("empty")
        .columns(table_columns(preview))
        .no_data_text(preview.text("empty"))
        .disabled(preview.disabled());
    server_table(ui, preview);
}

const SERVER_ROWS: [(&str, i32); 8] = [
    ("scroll_one", 64),
    ("scroll_two", 12),
    ("scroll_three", 36),
    ("scroll_four", 40),
    ("scroll_five", 32),
    ("scroll_six", 48),
    ("scroll_seven", 16),
    ("scroll_eight", 8),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableLoad {
    Data,
    Automatic,
    Pixels,
    Rows,
}

fn server_table(ui: &mut Ui, preview: &Preview) {
    ui.minecraft_text("server_title")
        .text(preview.text("table_server_mode"))
        .font_size(17.0);
    let options = Signal::new(MinecraftDataTableOptions {
        items_per_page: 3,
        ..Default::default()
    });
    let loading = Signal::new(TableLoad::Data);
    let content = preview.clone();
    ui.scope("server_page", {
        let loading = loading.clone();
        move |ui| {
            let load = loading.get();
            let query = options.get();
            let rows = server_rows(&content, &query);
            let table = ui
                .minecraft_data_table("page")
                .columns(table_columns(&content))
                .mode(MinecraftDataTableMode::Server)
                .items_length(SERVER_ROWS.len())
                .rows(rows)
                .loading(load != TableLoad::Data)
                .bind_options(options.clone())
                .items_per_page_options(vec![3, 5])
                .items_per_page_text(content.text("rows_per_page"))
                .loading_text(content.text("loading"))
                .disabled(content.disabled());
            match load {
                TableLoad::Pixels => {
                    table.loading_height(MinecraftDataLoadingHeight::Pixels(180.0))
                }
                TableLoad::Rows => table.loading_height(MinecraftDataLoadingHeight::Rows(4)),
                _ => table,
            };
        }
    });
    for (key, mode) in [
        ("table_loading_auto", TableLoad::Automatic),
        ("table_loading_pixels", TableLoad::Pixels),
        ("table_loading_rows", TableLoad::Rows),
    ] {
        let loading = loading.clone();
        ui.minecraft_button(key)
            .text(preview.text(key))
            .disabled(preview.disabled())
            .on_activate(move |_| {
                loading.set(if loading.peek() == mode {
                    TableLoad::Data
                } else {
                    mode
                });
            });
    }
}

fn table_columns(preview: &Preview) -> Vec<MinecraftDataColumn> {
    vec![
        MinecraftDataColumn::new("biome", preview.text("biome")),
        MinecraftDataColumn::new("count", preview.text("item_count")).width(88.0),
    ]
}

fn server_rows(preview: &Preview, query: &MinecraftDataTableOptions) -> Vec<MinecraftDataRow> {
    // 用本地固定数据模拟服务端排序和分页，回调与真实数据源使用同一查询结构。
    let mut rows = SERVER_ROWS.map(|(key, count)| (key, preview.text(key).get(), count));
    if let Some(sort) = query.sort_by.first() {
        rows.sort_by(|left, right| {
            let ordering = if sort.key == "count" {
                left.2.cmp(&right.2)
            } else {
                left.1.cmp(&right.1)
            };
            if sort.order == MinecraftDataSortOrder::Descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
    }
    rows.into_iter()
        .skip(query.page.saturating_sub(1) * query.items_per_page)
        .take(query.items_per_page)
        .map(|(key, title, count)| {
            MinecraftDataRow::new(key)
                .cell("biome", title)
                .cell("count", count)
        })
        .collect()
}
