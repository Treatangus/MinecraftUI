/*! 真实构建器、组合式图标、窗口隔离和激活反馈。 */
use minecraftui::{
    AssetError, Command, IconAsset, ImageSource, MinecraftIconSet, Sound, prelude::*,
};
use std::collections::HashSet;

/** 资源用例共享的布局区域。 */
fn area() -> Bounds {
    Bounds {
        width: 420.,
        height: 400.,
        ..Default::default()
    }
}

/** 检查图标名称唯一且图标集选择正确。 */
#[test]
fn generated_icons_have_unique_names_and_select_the_correct_set() {
    let mut names = HashSet::new();
    for icon in MinecraftIcons::ALL {
        let name = icon.as_str();
        assert!(names.insert(name));
        assert!(MinecraftIconSet::from_name(name).contains(name), "{name}");
    }
    let expected = [
        MinecraftIconSet::Normal,
        MinecraftIconSet::Key,
        MinecraftIconSet::Color,
    ]
    .into_iter()
    .map(|set| set.names().len())
    .sum::<usize>();
    assert_eq!(names.len(), expected);
    let mut ui = Ui::new();
    ui.icon(MinecraftIcons::PLAYERS);
    ui.button("Details").icon(MinecraftIcons::CHEVRON_RIGHT);
    let mut scene = ui.mount();
    scene.layout(area());
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    assert!(
        commands
            .iter()
            .any(|cmd| matches!(cmd, Command::IconPath { .. }))
    );
}

/** 验证同一应用的按钮和图标共享注册路径，其他应用无法访问。 */
#[test]
fn registered_path_is_shared_by_buttons_and_icons_but_stays_in_its_app() {
    let mut assets = AssetRegistry::new();
    /** 按钮和图标共同引用的测试资源路径。 */
    const PATH: &str = "M2 2H22V22H2Z";
    assert_eq!(
        assets.register_icon("badge", IconAsset::new(PATH)),
        Err(AssetError::InvalidName)
    );
    assets
        .register_icon("friends:badge", IconAsset::new(PATH))
        .unwrap();
    assert_eq!(
        assets.register_icon("friends:badge", IconAsset::new("M0 0H1")),
        Err(AssetError::Duplicate)
    );
    assets.register_image("pack:badge", vec![1, 2, 3]).unwrap();
    assert_eq!(
        assets.register_image("pack:bad", ImageSource::named("pack:badge")),
        Err(AssetError::InvalidData)
    );
    let make = |assets| {
        let mut app = Application::with_assets(assets, |ui| {
            ui.icon("friends:badge");
            ui.button("Open").icon("friends:badge");
        });
        app.layout(area());
        app
    };
    let mut first = make(assets);
    let mut second = make(AssetRegistry::new());
    assert!(first.assets().unwrap().image("pack:badge").is_some());
    for (app, expected) in [(&mut first, 2), (&mut second, 0)] {
        let mut commands = Vec::new();
        app.scene_mut().paint(&mut commands);
        assert_eq!(
            commands
                .iter()
                .filter(
                    |command| matches!(command,Command::IconPixels{path,..} if path.as_ref()==PATH)
                )
                .count(),
            expected
        );
    }
}

/** 核对声音只由目标触发并服从祖先的静音设置。 */
#[test]
fn custom_sound_is_scoped_to_the_target_and_respects_ancestor_mute() {
    /** 目标控件绑定的自定义测试音效。 */
    const SOUND: Sound = Sound::Named("friends:join");
    let mut ui = Ui::new();
    ui.button("Audible").activation_sound(SOUND);
    ui.column().sound(false).content(|ui| {
        ui.button("Muted").activation_sound(SOUND);
    });
    let mut scene = ui.mount();
    scene.layout(area());
    for (label, expected) in [("Audible", Some(SOUND)), ("Muted", None)] {
        let node = scene
            .semantics()
            .into_iter()
            .find(|n| n.label == label)
            .unwrap();
        assert!(scene.activate_semantic(&node.path));
        assert_eq!(scene.take_sound(), expected);
        assert!(scene.take_sound().is_none());
    }
}
