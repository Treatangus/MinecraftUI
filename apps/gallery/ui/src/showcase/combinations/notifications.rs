/*! 同一个设置行调用两次，父页面接收语义事件。 */
use crate::views::notification::{NotificationEvent, notification_row};
use minecraftui::prelude::*;

/** 两个业务值彼此独立，父级只持有需要保存的值和事件记录。 */
pub(super) fn show(ui: &mut Ui, zh: bool, density: Density) {
    let friends = ui.saveable("notifications/friends", true);
    let downloads = ui.saveable("notifications/downloads", false);
    let events = ui.state((0_u32, String::new()));

    let log = events.clone();
    ui.section().density(density).content(move |ui| {
        let title = if zh { "好友上线" } else { "Friends" };
        let detail = if zh {
            "有好友进入游戏时通知我。"
        } else {
            "Notify me when a friend joins."
        };
        let first = log.clone();
        ui.key("friends", |ui| {
            notification_row(ui, "players", title, detail, &friends, move |event| {
                record(&first, title, event, zh)
            });
        });

        let title = if zh { "下载完成" } else { "Downloads" };
        let detail = if zh {
            "资源包下载完成时通知我。"
        } else {
            "Notify me when a pack is ready."
        };
        let second = log.clone();
        ui.key("downloads", |ui| {
            notification_row(ui, "download", title, detail, &downloads, move |event| {
                record(&second, title, event, zh)
            });
        });
    });

    ui.view(move |ui| {
        let (count, message) = events.get();
        let title = if zh {
            format!("父级收到 {count} 次事件")
        } else {
            format!("Parent events   {count}")
        };
        ui.column()
            .gap(4.)
            .margin((0., 8., 0., 0.))
            .test_tag("event-log")
            .content(|ui| {
                ui.text(title).font_size(15.).color(0xffa5df87);
                if count > 0 {
                    ui.text(message).font_size(15.).wrap(true);
                }
            });
    });
}

/** 日志由页面显示，组合行无需知道数据最终保存到哪里。 */
fn record(log: &Signal<(u32, String)>, title: &str, event: NotificationEvent, zh: bool) {
    let (action, source) = match event {
        NotificationEvent::Changed(change) => {
            let text = match (zh, change.new_value) {
                (true, true) => "已开启",
                (true, false) => "已关闭",
                (false, true) => "On",
                (false, false) => "Off",
            };
            (text, change.source)
        }
        NotificationEvent::Details { expanded, source } => {
            let text = match (zh, expanded) {
                (true, true) => "展开说明",
                (true, false) => "收起说明",
                (false, true) => "Show details",
                (false, false) => "Hide details",
            };
            (text, source)
        }
    };
    let input = match source {
        InputSource::Mouse => ["Mouse", "鼠标"],
        InputSource::Touch => ["Touch", "触摸"],
        InputSource::Pen => ["Pen", "触控笔"],
        InputSource::Keyboard => ["Keyboard", "键盘"],
        InputSource::Accessibility => ["Accessibility", "辅助操作"],
    }[usize::from(zh)];
    let count = log.peek().0.saturating_add(1);
    log.set((count, format!("{title} · {action} · {input}")));
}

/** 仅恢复当前例子的显式值，不改动页面选择和滚动位置。 */
pub(super) fn reset(state: &UiState) {
    state.signal("notifications/friends", true).set(true);
    state.signal("notifications/downloads", false).set(false);
}
