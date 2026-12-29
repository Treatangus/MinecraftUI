/*! 覆盖 Android 旋转时窗口尺寸和系统遮挡分两次更新的情况。 */
use minecraftui::{
    Bounds, Command, Insets, Layout, MainAxisAlignment, MinecraftAppBar, MinecraftAppBarButton,
};
use minecraftui_gallery::Gallery;

/** 从绘制结果中提取应用栏标题边界。 */
fn title_bounds(commands: &[Command]) -> Bounds {
    commands
        .iter()
        .find_map(|cmd| match cmd {
            Command::LabelText { text, bounds, .. } if text == "MinecraftUI" => Some(*bounds),
            _ => None,
        })
        .expect("visible app bar title")
}

/** 检查旋转屏幕后状态栏和屏幕缺口不会影响操作尺寸与居中。 */
#[test]
fn rotating_with_status_and_cutout_insets_preserves_action_size_and_center() {
    let mut gallery = Gallery::new();
    let mut route = gallery.state.navigation_snapshot();
    route.page = "MinecraftSwitch".to_owned();
    route.language = "zh-Hans".to_owned();
    gallery.state.restore_navigation(route);
    for (w, h, left, top, right, insets_first) in [
        (360., 780., 0., 38., 0., true),
        (780., 360., 34., 0., 0., false),
        (780., 360., 0., 0., 34., true),
        (360., 780., 0., 38., 0., false),
    ] {
        if insets_first {
            gallery
                .window
                .scene_mut()
                .set_safe_area(Insets::new(left, top, right, 0.));
            gallery.window.resize(w, h);
        } else {
            gallery.window.resize(w, h);
            gallery
                .window
                .scene_mut()
                .set_safe_area(Insets::new(left, top, right, 0.));
        }
        let commands = gallery.window.commands();
        let title = title_bounds(&commands);
        assert_eq!((title.y, title.height), (top, 48.), "title at {w}×{h}");
        let actions: Vec<_> = gallery
            .window
            .scene()
            .semantics()
            .into_iter()
            .filter(|n| n.tags.iter().any(|part| part == "toolbar") && n.bounds.width > 0.)
            .collect();
        assert!(actions.len() >= 3, "missing toolbar actions at {w}×{h}");
        for action in &actions {
            let b = action.bounds;
            assert_eq!((b.y, b.height), (top, 48.), "{:?}", action.path);
            assert!(
                b.x >= left - 0.01 && b.x + b.width <= w - right + 0.01,
                "{b:?}"
            );
        }
        let nav = actions
            .iter()
            .find(|a| a.path.iter().any(|s| s == "navigation"))
            .unwrap();
        assert_eq!(nav.bounds.width, 48.);
        assert!(title.x >= nav.bounds.x + nav.bounds.width);
        if let Some(dir) = std::env::var_os("MINECRAFTUI_CAPTURE_DIR") {
            let mut pixels = vec![0; (w * h * 4.) as usize];
            assert!(minecraftui::Renderer::new().draw(
                &commands,
                &mut pixels,
                w as usize,
                h as usize,
                w as usize * 4,
                1.,
            ));
            std::fs::write(
                std::path::PathBuf::from(dir).join(format!("toolbar-{left}-{w}-{h}.rgba")),
                pixels,
            )
            .unwrap();
        }
    }
}

/** 验证不对称操作和屏幕缺口下的标题对齐。 */
#[test]
fn centered_title_accounts_for_asymmetric_actions_and_side_cutouts() {
    for (left, right, width) in [(34., 0., 780.), (0., 34., 780.), (0., 0., 360.)] {
        let bar = MinecraftAppBar::new()
            .height(52.)
            .navigation_icon("menu")
            .title("MinecraftUI")
            .title_alignment(MainAxisAlignment::Center)
            .right_width(150.)
            .actions(|| {
                vec![
                    MinecraftAppBarButton::new()
                        .text("English")
                        .into_node("lang", Layout::default()),
                ]
            });
        let mut scene = bar
            .into_node(
                "top",
                Layout {
                    padding: Some(Insets::new(left, 0., right, 0.)),
                    ..Layout::default()
                },
            )
            .mount();
        scene.layout(Bounds {
            width,
            height: 360.,
            ..Bounds::default()
        });
        let mut commands = vec![];
        scene.paint(&mut commands);
        let title = title_bounds(&commands);
        let lang = scene.bounds_for(&["top", "bar", "right", "lang"]).unwrap();
        assert!(title.x >= left + 48. && title.x + title.width <= lang.x);
        assert_eq!((lang.width, lang.height), (150., 48.));
        if width > 360. {
            assert!(
                (title.x + title.width * 0.5 - width * 0.5).abs() < 0.01,
                "{title:?}"
            );
        }
    }
}
