/*! 状态提示的颜色和手动关闭示例。 */

use minecraftui::{Binding, MinecraftAlertVariant, Signal, Ui};

use crate::showcase::catalog::{ComponentPage, Group};
use crate::showcase::{Preview, page::next_line};

/** 状态提醒页的配色与关闭事件。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftAlert",
    group: Group::Feedback,
    icon: "warning",
    supports_disabling: false,
    render: alert,
    properties: &[
        "leading_icon",
        "actions",
        "density",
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
    example: sample!(feedback::alert),
};

/** 展示可手动关闭的多种状态提醒。 */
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
    let warning_visible = ui.state(true);
    let content = preview.clone();
    ui.view(move |ui| {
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
            ui.button(content.text("alert_restore_warning"))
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

/** 构造指定样式的单条状态提醒。 */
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
    let alert = ui.alert(body).font_size(size).title(title).variant(variant);
    let alert = if variant == MinecraftAlertVariant::Warning {
        alert
            .leading_icon("warning")
            .density(minecraftui::Density::Compact)
    } else {
        alert
    };
    if let Some(visible) = closable {
        alert.closable(true).on_close(move || {
            visible.set(false);
        });
    }
}

/** 在提醒内容中排列多行文字。 */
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
