/*! 自定义宿主独立接收绘制命令和声音请求。无需 Skia 或平台窗口。 */
use minecraftui::{Application, Bounds, InteractionSettings, SemanticRole, Sound, Ui};

/** 同一个视图函数可以挂到多个独立的窗口上。 */
fn content(ui: &mut Ui) {
    ui.button("Play").on_activate(|_| {});
}

/** 由宿主为每个逻辑窗口安装各自的偏好。 */
fn window(sound_enabled: bool) -> Application {
    let mut app = Application::new(content);
    app.scene_mut()
        .set_interaction_settings(InteractionSettings {
            sound_enabled,
            ..Default::default()
        });
    app.layout(Bounds {
        width: 320.,
        height: 160.,
        ..Bounds::default()
    });
    app
}

/** 通过语义树执行一次操作，不依赖按钮位置或测试标签。 */
fn press(app: &mut Application) {
    let button = app
        .scene()
        .semantics()
        .into_iter()
        .find(|item| item.role == SemanticRole::Button)
        .unwrap();
    assert!(app.scene_mut().activate_semantic(&button.path));
}

/** 验证单次消费、窗口隔离和暂停时的旧请求清理。 */
fn main() {
    let mut active = window(true);
    let mut muted = window(false);
    press(&mut active);
    press(&mut muted);
    assert_eq!(active.scene_mut().take_sound(), Some(Sound::Click));
    assert_eq!(active.scene_mut().take_sound(), None);
    assert_eq!(muted.scene_mut().take_sound(), None);
    active.with_prepared_frame(16, |_, commands| assert!(!commands.is_empty()));
    press(&mut active);
    active.suspend();
    active.with_prepared_frame(32, |_, commands| assert!(commands.is_empty()));
    active.resume();
    active.with_prepared_frame(48, |_, commands| assert!(!commands.is_empty()));
    assert_eq!(active.scene_mut().take_sound(), None);
}
