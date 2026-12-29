/*! 展示应用的主侧栏设置，由导航区与设置页共享。 */

use minecraftui::{
    Binding, MinecraftListDivider, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftListStyle, Signal, Ui,
};

use super::Preview;

/** 侧栏偏好设置页的稳定导航标识。 */
pub(super) const ID: &str = "sidebar_settings";
/** 侧栏可切换的三种选中效果。 */
const STYLES: [(&str, MinecraftListSelectionStyle); 3] = [
    ("sidebar_fill", MinecraftListSelectionStyle::Fill),
    ("sidebar_accent", MinecraftListSelectionStyle::LeadingAccent),
    ("sidebar_outline", MinecraftListSelectionStyle::Outline),
];
/** 侧栏图标默认边长。 */
const DEFAULT_ICON_SIZE: u8 = 24;

/** 独立于页面内容的侧栏交互与视觉选项。 */
#[derive(Clone)]
pub(super) struct SidebarAppearance {
    /** 当前选中项的视觉预设名称。 */
    selection: Signal<String>,
    /** 是否启用凸起样式。 */
    raised: Signal<bool>,
    /** 紧凑布局中是否显示文字标签。 */
    pub labels: Signal<bool>,
    /** 是否显示尾部提示。 */
    pub trail: Signal<bool>,
    /** 侧栏图标的逻辑边长。 */
    pub icon_size: Signal<u8>,
}

impl Default for SidebarAppearance {
    /** 建立首次显示的导航样式。 */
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
    /** 根据外观偏好选择列表容器样式。 */
    pub(super) fn style(&self) -> MinecraftListStyle {
        if self.raised.get() {
            MinecraftListStyle::Raised
        } else {
            MinecraftListStyle::Flat
        }
    }

    /** 将保存的选中方式转换为原生列表的选择样式。 */
    pub(super) fn selection_style(&self) -> MinecraftListSelectionStyle {
        let key = self.selection.get();
        STYLES
            .iter()
            .find(|entry| entry.0 == key)
            .map_or(STYLES[0].1, |entry| entry.1)
    }

    /** 恢复侧栏默认值，不切换当前页面。 */
    fn reset(&self) {
        self.selection.set(STYLES[0].0.to_owned());
        self.raised.set(false);
        self.labels.set(true);
        self.trail.set(true);
        self.icon_size.set(DEFAULT_ICON_SIZE);
    }

    /** 把可持久恢复的侧栏偏好编码为字符串。 */
    pub(super) fn snapshot(&self) -> String {
        format!(
            "{},{},{},{},{}",
            self.selection.peek(),
            self.raised.peek(),
            self.labels.peek(),
            self.trail.peek(),
            self.icon_size.peek()
        )
    }

    /** 校验保存的选项并恢复有效值。 */
    pub(super) fn restore(&self, saved: &str) {
        /* 旧快照没有外观字段，损坏的字段也不应让导航图标消失。 */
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

/** 提供调整侧栏样式与图标的设置界面。 */
pub(super) fn content(ui: &mut Ui, preview: &Preview) {
    let appearance = &preview.sidebar_appearance;
    let selection = appearance.selection.clone();
    let items = STYLES.map(|(key, _)| MinecraftListItem::new(key, preview.text(key)));
    ui.panel()
        .title(preview.text("sidebar_selected_style"))
        .content(move |ui| {
            ui.list()
                .items(items.to_vec())
                .divider(MinecraftListDivider::Full)
                .bind_selection(&selection);
        });

    let state = preview.clone();
    ui.panel()
        .title(preview.text("sidebar_appearance"))
        .gap(0.0)
        .content(move |ui| {
            let appearance = &state.sidebar_appearance;
            for (key, signal) in [
                ("sidebar_raised", &appearance.raised),
                ("sidebar_compact_labels", &appearance.labels),
                ("sidebar_icon_trail", &appearance.trail),
            ] {
                ui.key(key, |ui| {
                    crate::settings::switch_item(ui, state.text(key), None, signal, false, |_| {});
                });
            }
            let value = appearance.icon_size.clone();
            let size = value.clone();
            ui.column().gap(4.).padding((12., 6.)).content(|ui| {
                ui.row().wrap(true).content(|ui| {
                    crate::settings::caption(ui, state.text("sidebar_icon_size"), None);
                    ui.text(Binding::derive(move || value.get().to_string()))
                        .width(minecraftui::Length::Auto);
                });
                ui.slider()
                    .frame(false)
                    .range(20..=28)
                    .segments(2)
                    .bind_value(size);
            });
            let preferences = appearance.clone();
            ui.button(state.text("sidebar_reset"))
                .margin(minecraftui::Insets::new(0.0, 12.0, 0.0, 0.0))
                .on_activate(move |_| preferences.reset());
        });
}
