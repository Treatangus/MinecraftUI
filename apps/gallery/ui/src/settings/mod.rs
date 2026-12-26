/*! Gallery 设置页的组合函数。文字、开关和数值字段使用框架公开的 Ore 控件。 */
use minecraftui::prelude::*;

/** 根据最近分区的密度选择统一边距。独立使用时采用紧凑模式。 */
pub fn padding(ui: &Ui) -> Insets {
    let density = ui
        .inherited::<Density>()
        .as_deref()
        .copied()
        .unwrap_or(Density::Compact);
    match density {
        Density::Compact => (12., 6.).into(),
        Density::Standard => (16., 8.).into(),
        Density::Comfortable => (20., 12.).into(),
    }
}

/** 完整的标题与说明，可与任意尾部操作放在同一个自动换行的行内。 */
pub fn caption(
    ui: &mut Ui,
    title: impl Into<Binding<String>>,
    description: Option<Binding<String>>,
) {
    let minimum = ui.font_size(120.);
    ui.column().min_width(minimum).gap(2.).content(|ui| {
        ui.text(title).font_size(17.).wrap(true);
        if let Some(description) = description {
            ui.text(description)
                .font_size(14.)
                .color(minecraftui::ThemeColor::TextSecondary)
                .wrap(true);
        }
    });
}

/** 仅展示说明的分组项。 */
pub fn information(
    ui: &mut Ui,
    title: impl Into<Binding<String>>,
    description: impl Into<Binding<String>>,
) {
    let inset = padding(ui);
    ui.column()
        .grouped(inset.left)
        .padding(inset)
        .content(|ui| {
            caption(ui, title, Some(description.into()));
        });
}

/** 整行是唯一开关。指示器复用原生动画，状态与业务通知均由本函数处理。 */
pub fn switch_item(
    ui: &mut Ui,
    title: impl Into<Binding<String>>,
    description: Option<Binding<String>>,
    enabled: &Signal<bool>,
    disabled: impl Into<Binding<bool>>,
    on_change: impl FnMut(ValueChange<bool>) + 'static,
) {
    let title = title.into();
    let disabled = disabled.into();
    let inset = padding(ui);
    let row = ui
        .row()
        .grouped(inset.left)
        .padding(inset)
        .gap(8.)
        .wrap(true)
        .align(CrossAxisAlignment::Center)
        .accessibility_label(title.clone())
        .disabled(disabled.clone())
        .bind_toggle(SemanticRole::Switch, enabled, on_change);
    let row = if let Some(detail) = &description {
        row.accessibility_description(detail.clone())
    } else {
        row
    };
    row.content(|ui| {
        caption(ui, title, description);
        ui.switch().indicator(enabled).disabled(disabled);
    });
}

/** 音量的标签和滑块共享同一数值。业务决定是否把该值提交到持久化配置。 */
pub fn volume_item(
    ui: &mut Ui,
    title: impl Into<Binding<String>>,
    description: Option<Binding<String>>,
    volume: &Signal<u8>,
    disabled: impl Into<Binding<bool>>,
) {
    let title = title.into();
    let value = volume.clone();
    let inset = padding(ui);
    ui.column()
        .padding(inset)
        .grouped(inset.left)
        .gap(4.)
        .content(|ui| {
            ui.row().wrap(true).gap(8.).content(|ui| {
                caption(ui, title.clone(), description);
                ui.text(Binding::derive(move || format!("{}%", value.get())))
                    .width(Length::Auto);
            });
            ui.slider()
                .frame(false)
                .accessibility_label(title)
                .bind_value(volume)
                .disabled(disabled);
        });
}
