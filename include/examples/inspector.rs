/*! Cargo 启用 inspector 特性后，在自己的窗口放置一个本地检查按钮。 */
use minecraftui::{Locale, prelude::*};

/** 由应用决定工具入口。面板与被检查页面使用不同的场景。 */
fn main() {
    let inspector = Inspector::new().locale(Locale::ZhHans);
    let open = inspector.clone();
    let mut window = Application::new(move |ui| {
        let menu = open.clone();
        ui.button("检查控件").on_activate(move |_| menu.open());
        ui.switch().text("好友上线").default_checked(true);
    })
    .with_inspector(inspector.clone());

    window.resize(400., 720.);
    inspector.open();
    let _ = window.commands();
    let snapshot = inspector.snapshot().unwrap();
    assert!(
        snapshot
            .nodes
            .iter()
            .any(|node| node.name == "MinecraftSwitch")
    );
    inspector.close();
    assert!(inspector.snapshot().is_none());
}
