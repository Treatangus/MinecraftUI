//! 状态提示的颜色和手动关闭示例。

use minecraftui::{Binding, MinecraftAlertVariant, Signal, Ui};

use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::{Preview, page::next_line};

pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAlert",
    group: Group::Feedback,
    icon: "warning",
    supports_disabling: false,
    render: alert,
    properties: &[
        "title",
        "text",
        "variant",
        "closable",
        "elevation",
        "title_content",
        "content",
        "font_size",
    ],
    events: &["on_close(FnMut())"],
    dsl: r#"
ui.minecraft_alert("backup")
    .title("Backup required")
    .text("Save a copy before changing the world.")
    .variant(MinecraftAlertVariant::Warning)
    .closable(true);
"#,
};

fn alert(ui: &mut Ui, preview: &Preview) {
    alert_example(
        ui,
        preview,
        MinecraftAlertVariant::Info,
        "state_info",
        "alert_info_body",
        None,
    );
    alert_example(
        ui,
        preview,
        MinecraftAlertVariant::Success,
        "alert_success_title",
        "alert_success_body",
        None,
    );
    let warning_visible = Signal::new(true);
    let content = preview.clone();
    ui.scope("warning_example", move |ui| {
        if warning_visible.get() {
            alert_example(
                ui,
                &content,
                MinecraftAlertVariant::Warning,
                "state_warning",
                "alert_warning_body",
                Some(warning_visible.clone()),
            );
        } else {
            let visible = warning_visible.clone();
            ui.minecraft_button("restore_warning")
                .text(content.text("alert_restore_warning"))
                .on_activate(move |_| {
                    visible.set(true);
                });
        }
    });
    alert_example(
        ui,
        preview,
        MinecraftAlertVariant::Error,
        "alert_error_title",
        "alert_error_body",
        None,
    );
}

fn alert_example(
    ui: &mut Ui,
    preview: &Preview,
    variant: MinecraftAlertVariant,
    caption: &'static str,
    body: &'static str,
    closable: Option<Signal<bool>>,
) {
    let display_width = preview.example_width();
    let size = if display_width < 235.0 { 13.0 } else { 16.0 };
    let padding = if closable.is_some() { 82.0 } else { 42.0 };
    let width = (display_width - padding).max(size);
    let title = alert_lines(preview.text(caption), width, size);
    let body = alert_lines(preview.text(body), width, size);
    let alert = ui
        .minecraft_alert(caption)
        .font_size(size)
        .title(title)
        .text(body)
        .variant(variant);
    if let Some(visible) = closable {
        alert.closable(true).on_close(move || {
            visible.set(false);
        });
    }
}

fn alert_lines(text: Binding<String>, width: f32, size: f32) -> Binding<String> {
    Binding::derive(move || {
        let text = text.get();
        let mut remaining = text.as_str();
        let mut lines = Vec::new();
        while !remaining.is_empty() {
            let (line, next) = next_line(remaining, width, size);
            lines.push(line);
            remaining = next.trim_start();
        }
        lines.join("\n")
    })
}
