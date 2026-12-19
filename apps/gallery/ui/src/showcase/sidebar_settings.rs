//! 展示应用的主侧栏设置，由导航区与设置页共享。

use minecraftui::{
    Binding, MinecraftListDivider, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftListStyle, Signal, Ui,
};

use super::Preview;

pub(super) const ID: &str = "sidebar_settings";
const STYLES: [(&str, MinecraftListSelectionStyle); 3] = [
    ("sidebar_fill", MinecraftListSelectionStyle::Fill),
    ("sidebar_accent", MinecraftListSelectionStyle::LeadingAccent),
    ("sidebar_outline", MinecraftListSelectionStyle::Outline),
];
const DEFAULT_ICON_SIZE: u8 = 24;

#[derive(Clone)]
pub(super) struct SidebarAppearance {
    selection: Signal<String>,
    raised: Signal<bool>,
    pub labels: Signal<bool>,
    pub trail: Signal<bool>,
    pub icon_size: Signal<u8>,
}

impl Default for SidebarAppearance {
    fn default() -> Self {
        Self {
            selection: Signal::new(STYLES[0].0.to_owned()),
            raised: Signal::new(false),
            labels: Signal::new(true),
            trail: Signal::new(true),
            icon_size: Signal::new(DEFAULT_ICON_SIZE),
        }
    }
}

impl SidebarAppearance {
    pub fn style(&self) -> MinecraftListStyle {
        if self.raised.get() {
            MinecraftListStyle::Raised
        } else {
            MinecraftListStyle::Flat
        }
    }

    pub fn selection_style(&self) -> MinecraftListSelectionStyle {
        let key = self.selection.get();
        STYLES
            .iter()
            .find(|entry| entry.0 == key)
            .map_or(STYLES[0].1, |entry| entry.1)
    }

    fn reset(&self) {
        self.selection.set(STYLES[0].0.to_owned());
        self.raised.set(false);
        self.labels.set(true);
        self.trail.set(true);
        self.icon_size.set(DEFAULT_ICON_SIZE);
    }

    pub fn snapshot(&self) -> String {
        format!(
            "{},{},{},{},{}",
            self.selection.peek(),
            self.raised.peek(),
            self.labels.peek(),
            self.trail.peek(),
            self.icon_size.peek()
        )
    }

    pub fn restore(&self, saved: &str) {
        // 旧快照没有外观字段，损坏的字段也不应让导航图标消失。
        let fields: Vec<_> = saved.splitn(6, ',').collect();
        let [selection, raised, labels, trail, size] = fields.as_slice() else {
            return;
        };
        if STYLES.iter().any(|entry| entry.0 == *selection)
            && let (Ok(raised), Ok(labels), Ok(trail), Ok(size @ (20 | 24 | 28))) =
                (raised.parse(), labels.parse(), trail.parse(), size.parse())
        {
            self.selection.set((*selection).to_owned());
            self.raised.set(raised);
            self.labels.set(labels);
            self.trail.set(trail);
            self.icon_size.set(size);
        }
    }
}

pub(super) fn content(ui: &mut Ui, preview: &Preview) {
    let appearance = &preview.sidebar_appearance;
    let selection = appearance.selection.clone();
    let items = STYLES.map(|(key, _)| MinecraftListItem::new(key, preview.text(key)));
    ui.minecraft_panel("selection")
        .title(preview.text("sidebar_selected_style"))
        .content(move |ui| {
            ui.minecraft_list("styles")
                .items(items.to_vec())
                .divider(MinecraftListDivider::Full)
                .bind_single(selection.clone());
        });

    let state = preview.clone();
    ui.minecraft_panel("appearance")
        .title(preview.text("sidebar_appearance"))
        .gap(0.0)
        .content(move |ui| {
            let appearance = &state.sidebar_appearance;
            for (key, signal) in [
                ("sidebar_raised", &appearance.raised),
                ("sidebar_compact_labels", &appearance.labels),
                ("sidebar_icon_trail", &appearance.trail),
            ] {
                let value = signal.clone();
                ui.minecraft_setting_item(key)
                    .title(state.text(key))
                    .trailing(move |ui| {
                        ui.minecraft_switch("enabled")
                            .frame(false)
                            .bind_checked(value.clone());
                    });
            }
            let value = appearance.icon_size.clone();
            let size = value.clone();
            ui.minecraft_setting_item("icon_size")
                .title(state.text("sidebar_icon_size"))
                .value(Binding::derive(move || value.get().to_string()))
                .divider(false)
                .content(move |ui| {
                    ui.minecraft_slider("size")
                        .frame(false)
                        .range(20..=28)
                        .segments(2)
                        .bind_value(size.clone());
                });
            let preferences = appearance.clone();
            ui.minecraft_button("reset")
                .text(state.text("sidebar_reset"))
                .margin(minecraftui::Insets::new(0.0, 12.0, 0.0, 0.0))
                .on_activate(move |_| preferences.reset());
        });
}
