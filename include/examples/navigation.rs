/*! 两个普通页面函数和一个带参数的页面。可直接用无窗口宿主验证进入和返回。 */
use minecraftui::{Key, prelude::*};

/** 业务自己定义路由和参数。 */
#[derive(Clone, PartialEq)]
enum Page {
    /** 设置入口。 */
    Settings,
    /** 通知偏好。 */
    Notifications,
    /** 消息编号。 */
    Detail(/** 消息的业务标识。 */ u64),
}

/** 任意可组合内容都可以作为页面，导航句柄可直接交给事件回调。 */
fn app(ui: &mut Ui) {
    ui.navigation(Page::Settings, |ui, page, nav| match page {
        Page::Settings => {
            ui.button("通知").on_activate(move |_| {
                nav.push(Page::Notifications);
            });
        }
        Page::Notifications => {
            let enabled = ui.saveable("friends", true);
            ui.switch().text("好友上线").bind_checked(&enabled);
            ui.button("查看详情").on_activate(move |_| {
                nav.push(Page::Detail(42));
            });
        }
        Page::Detail(id) => {
            ui.text(format!("提醒编号 {id}"));
            ui.button("返回").on_activate(move |_| {
                nav.pop();
            });
        }
    });
}

/** 用同一套窗口接口验证键盘前进与返回。 */
fn main() {
    let mut window = Application::new(app);
    window.resize(380., 720.);
    assert!(window.key(Key::Tab));
    assert!(window.key(Key::Enter));
    window.tick(16);
    assert!(
        window
            .scene()
            .semantics()
            .iter()
            .any(|n| n.label == "好友上线")
    );
    assert!(window.key(Key::Escape));
    window.tick(32);
    assert!(
        window
            .scene()
            .semantics()
            .iter()
            .any(|n| n.label == "通知" && n.focused)
    );
}
