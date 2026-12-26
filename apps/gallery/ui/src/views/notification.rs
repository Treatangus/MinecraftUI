/*! 一个普通 Rust 函数封装可复用的 Ore UI 设置行。 */
use minecraftui::prelude::*;
use std::rc::Rc;

/** 父级能区分值变化和说明按钮，不必猜测点击位置。 */
#[derive(Clone, Copy)]
pub enum NotificationEvent {
    /** 原生开关请求切换值，携带新值和实际输入来源。 */
    Changed(/** 开关给出的值变化和输入来源。 */ ValueChange<bool>),
    /** 用户切换说明文字的展开状态。 */
    Details {
        /** 切换后说明是否展开。 */
        expanded: bool,
        /** 触发本次说明切换的输入来源。 */
        source: InputSource,
    },
}

/** 开关状态由调用者持有，是否展开说明只属于这一行。 */
pub fn notification_row(
    ui: &mut Ui,
    icon: &'static str,
    title: &'static str,
    detail: &'static str,
    enabled: &Signal<bool>,
    on_event: impl Fn(NotificationEvent) + 'static,
) {
    let expanded = ui.state(false);
    let notify = Rc::new(on_event);
    let on_toggle = notify.clone();
    let inset = crate::settings::padding(ui);

    ui.column().grouped(inset.left).content(|ui| {
        ui.row()
            .padding(inset)
            .gap(6.)
            .align(CrossAxisAlignment::Center)
            .accessibility_label(title)
            .bind_toggle(SemanticRole::Switch, enabled, move |change| {
                on_toggle(NotificationEvent::Changed(change));
            })
            .content(|ui| {
                ui.icon(icon).size((20., 20.));
                ui.text(title).font_size(16.).wrap(true);
                /* 指示器保留原生动画。整行处理一次激活和一次反馈。 */
                ui.switch().indicator(enabled);

                let open = expanded.clone();
                ui.icon_button()
                    .icon("question-mark")
                    .icon_size(18.)
                    .size((36., 36.))
                    .test_tag("details")
                    .accessibility_label(detail)
                    .on_activate(move |source| {
                        let expanded = !open.peek();
                        open.set(expanded);
                        notify(NotificationEvent::Details { expanded, source });
                    });
            });

        ui.text(detail)
            .test_tag("notification-description")
            .margin((inset.left, 0., inset.right, inset.bottom))
            .font_size(14.)
            .wrap(true)
            .color(minecraftui::ThemeColor::TextSecondary)
            .visible(&expanded);
    });
}
