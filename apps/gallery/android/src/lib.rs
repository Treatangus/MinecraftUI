/*! Gallery 的 Android 入口。平台事件、绘制、文件选择、输入法和辅助功能由框架管理。 */
#[cfg(target_os = "android")]
use minecraftui::android::Activity;
#[cfg(target_os = "android")]
use minecraftui_gallery::Gallery;
#[cfg(target_os = "android")]
use std::rc::Rc;

/** 只恢复应用自己的偏好与导航，窗口仍由框架创建和持有。 */
#[cfg(target_os = "android")]
fn create(saved: Option<&str>) -> Activity {
    let Gallery { window, state } = Gallery::new();
    if let Some(saved) = saved {
        state.restore_window(saved);
    }
    let state = Rc::new(state);
    let locale = state.clone();
    Activity::new(window)
        .on_locale(move |language| locale.set_locale(language))
        .on_save_state(move || state.save_window())
}

#[cfg(target_os = "android")]
minecraftui::android_main!(create = create);
