/*! 用进度条和按钮展示下载任务的可用操作。 */
use minecraftui::{Binding, Density, Ui};

/** 暂停属于条目内部，进度由外部任务或演示按钮更新。 */
pub fn download_item(
    ui: &mut Ui,
    zh: bool,
    density: Density,
    file: &str,
    progress: &minecraftui::Signal<f32>,
) {
    let paused = ui.state(false);
    let inset = ui.provide(density, |ui| crate::settings::padding(ui));
    ui.column().padding(inset).gap(6.).content(|ui| {
        ui.row()
            .align(minecraftui::CrossAxisAlignment::Center)
            .gap(8.)
            .content(|ui| {
                ui.image(minecraftui::ImageSource::named("gallery:pack"))
                    .size((32., 32.));
                ui.text(file.to_owned()).wrap(true);
            });
        let value = progress.clone();
        let status = paused.clone();
        let percent = progress.clone();
        ui.text(Binding::derive(move || {
            match (zh, status.get(), percent.get() >= 100.) {
                (true, _, true) => "已完成",
                (false, _, true) => "Complete",
                (true, true, _) => "已暂停",
                (false, true, _) => "Paused",
                (true, false, _) => "下载中",
                (false, false, _) => "Downloading",
            }
            .to_owned()
        }))
        .font_size(14.)
        .color(0xffa5df87);
        ui.progress().value(Binding::derive(move || value.get()));
        ui.row().gap(8.).content(|ui| {
            let toggle = paused.clone();
            let completed = progress.clone();
            let state = paused.clone();
            ui.button(Binding::derive(move || {
                match (zh, state.get()) {
                    (true, true) => "继续",
                    (true, false) => "暂停",
                    (false, true) => "Resume",
                    (false, false) => "Pause",
                }
                .to_owned()
            }))
            .disabled(Binding::derive(move || completed.get() >= 100.))
            .on_activate(move |_| {
                toggle.set(!toggle.peek());
            });
            let flag = paused.clone();
            let next = progress.clone();
            let current = progress.clone();
            ui.button("+5%")
                .variant(minecraftui::MinecraftButtonVariant::Primary)
                .disabled(Binding::derive(move || flag.get() || current.get() >= 100.))
                .on_activate(move |_| {
                    next.set((next.peek() + 5.).min(100.));
                });
        });
    });
}
