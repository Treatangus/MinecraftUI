/*! 通过应用实际使用的导航快照、Skia 渲染器和可访问节点验证组合控件。 */
use minecraftui::Renderer;
use minecraftui_gallery::Gallery;

/** 切换到指定展示页面。 */
fn open(gallery: &mut Gallery, page: &str, width: usize, height: usize, scale: f32) {
    let mut route = gallery.state.navigation_snapshot();
    route.page = page.to_owned();
    route.language = "zh-Hans".to_owned();
    route.content_scroll = 0.;
    gallery.state.restore_navigation(route);
    gallery.window.scene_mut().set_font_scale(scale);
    gallery.window.resize(width as f32, height as f32);
    assert_eq!(gallery.state.navigation_snapshot().page, page);
}
/** 验证桌面和窄屏布局均可绘制核心页面。 */
#[test]
fn core_pages_draw_on_desktop_and_narrow_screens() {
    let mut gallery = Gallery::new();
    let mut renderer = Renderer::new();
    let mut time = 0;
    for (w, h, font) in [(1120usize, 820usize, 1.), (390, 820, 1.25)] {
        let mut pixels = vec![0; w * h * 4];
        for page in [
            "component_overview",
            "combinations",
            "MinecraftSwitch",
            "MinecraftSlider",
            "MinecraftSelect",
            "MinecraftNumberInput",
            "MinecraftProgress",
            "MinecraftExpansionPanel",
            "SettingsExamples",
            "MinecraftSection",
            "MinecraftList",
            "MinecraftTabs",
            "MinecraftSidebar",
            "MinecraftMenu",
            "MinecraftCard",
            "MinecraftDialog",
        ] {
            open(&mut gallery, page, w, h, font);
            time += 16;
            let commands = gallery
                .window
                .with_prepared_frame(time, |_, commands| commands.to_vec());
            if page == "combinations" {
                let nodes = gallery.window.scene().semantics();
                assert!(
                    nodes
                        .iter()
                        .any(|node| node.label == "好友上线" && node.checked == Some(true))
                );
                assert!(
                    nodes
                        .iter()
                        .any(|node| node.label == "下载完成" && node.checked == Some(false))
                );
            }
            assert!(
                renderer.draw(&commands, &mut pixels, w, h, w * 4, 1.),
                "{page}"
            );
            assert!(
                pixels.as_chunks::<4>().0.iter().any(|p| p != &pixels[..4]),
                "blank page {page}"
            );
            for node in gallery.window.scene().semantics() {
                let b = node.bounds;
                assert!(
                    b.width.is_finite() && b.height.is_finite() && b.width >= 0. && b.height >= 0.,
                    "{page} {:?}",
                    node.path
                );
            }
            if let Some(dir) = std::env::var_os("MINECRAFTUI_CAPTURE_DIR") {
                let path = std::path::PathBuf::from(dir).join(format!("{page}-{w}-{h}.rgba"));
                std::fs::write(path, &pixels).unwrap();
            }
        }
    }
}

/** 检查列表示例标题保留选定版本且没有清空操作。 */
#[test]
fn gallery_list_header_preserves_the_selected_version_without_a_clear_action() {
    let mut gallery = Gallery::new();
    open(&mut gallery, "combinations", 1120, 950, 1.);
    select_example(&mut gallery, 3, 1120, 950, 0);
    let get = |gallery: &Gallery, needle: &str| {
        gallery.window.scene().semantics().into_iter().find(|node| {
            node.path.iter().any(|item| item == "forge")
                && node.path.last().is_some_and(|id| id == needle)
        })
    };
    let initial = get(&gallery, "68.0.1").expect("first version");
    assert_eq!(initial.checked, Some(true));
    let next = get(&gallery, "68.0.0").unwrap();
    assert!(gallery.window.activate_semantic(&next.path));
    gallery.window.resize(1120., 950.);
    assert_eq!(get(&gallery, "68.0.0").unwrap().checked, Some(true));
    assert!(get(&gallery, "clear").is_none());
    let header = get(&gallery, "header").expect("Forge list header");
    assert_eq!(header.checked, Some(true));
    assert!(gallery.window.activate_semantic(&header.path));
    gallery.window.resize(1120., 950.);
    assert!(get(&gallery, "68.0.0").is_none());
    assert_eq!(get(&gallery, "header").unwrap().checked, Some(false));
    assert!(gallery.window.activate_semantic(&header.path));
    gallery.window.resize(1120., 950.);
    assert_eq!(get(&gallery, "68.0.0").unwrap().checked, Some(true));
    assert_eq!(get(&gallery, "68.0.1").unwrap().checked, Some(false));
}

/** 组合示例导航测试需要遍历的页面标识。 */
const EXAMPLE_IDS: [&str; 10] = [
    "notifications",
    "controls",
    "audio",
    "versions",
    "rendering",
    "mods",
    "downloads",
    "profile",
    "advanced",
    "search",
];

/** 通过示例选择器定位指定组合。 */
fn select_example(
    gallery: &mut Gallery,
    i: usize,
    width: usize,
    height: usize,
    mut now: u64,
) -> u64 {
    use minecraftui::{Key, Pointer};
    now += 16;
    gallery.window.tick(now);
    if !gallery.window.scene().bounds_by_tag("case-grid").is_empty() {
        let tag = format!("pick-{}", EXAMPLE_IDS[i]);
        let option = tagged(gallery, &tag);
        press(gallery, &option, &mut now);
        gallery.window.resize(width as f32, height as f32);
        assert_eq!(tagged(gallery, &tag).checked, Some(true));
        return now;
    }
    let picker = gallery
        .window
        .scene()
        .semantics()
        .into_iter()
        .find(|n| {
            n.tags.iter().any(|s| s == "example") && n.path.last().is_some_and(|s| s == "trigger")
        })
        .expect("example picker");
    let x = picker.bounds.x + picker.bounds.width * 0.5;
    let y = picker.bounds.y + picker.bounds.height * 0.5;
    gallery.window.touch_at(Pointer::Down { x, y }, now + 24);
    now += 48;
    gallery.window.touch_at(Pointer::Up { x, y }, now);
    gallery.window.resize(width as f32, height as f32);
    gallery.window.key(Key::Home);
    for _ in 0..i {
        gallery.window.key(Key::Down);
    }
    gallery.window.key(Key::Enter);
    gallery.window.resize(width as f32, height as f32);
    now
}

/** 验证网格或原生选择器能到达每个组合示例。 */
#[test]
fn every_combination_is_reachable_with_the_grid_or_native_picker() {
    let mut gallery = Gallery::new();
    let mut renderer = Renderer::new();
    let mut now = 0;
    let ids = EXAMPLE_IDS;
    for (width, height, font) in [(1120usize, 820usize, 1.), (390, 820, 1.25)] {
        open(&mut gallery, "combinations", width, height, font);
        let mut pixels = vec![0; width * height * 4];
        for (i, id) in ids.into_iter().enumerate() {
            /* 宽屏点选单选项，窄屏用触摸打开选择器后通过键盘定位。 */
            now = select_example(&mut gallery, i, width, height, now) + 250;
            /* 固定逻辑时刻。等待图片的实际耗时不应改变截图中的动画进度。 */
            let mut commands = gallery
                .window
                .with_prepared_frame(now, |_, commands| commands.to_vec());
            if matches!(id, "versions" | "mods" | "downloads") {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
                while !commands
                    .iter()
                    .any(|cmd| matches!(cmd, minecraftui::Command::Image { .. }))
                {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "{id} image failed to load on {width} px"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    commands = gallery
                        .window
                        .with_prepared_frame(now, |_, commands| commands.to_vec());
                }
            }
            let key = format!("{id}-0");
            let nodes = gallery.window.scene().semantics();
            assert!(
                nodes.iter().any(|n| n.tags.contains(&key)),
                "missing {key} at {width} px, present {:?}",
                nodes
                    .iter()
                    .filter(|n| n.tags.iter().any(|s| s == "example_body"))
                    .map(|n| &n.path)
                    .take(8)
                    .collect::<Vec<_>>()
            );
            assert!(
                renderer.draw(&commands, &mut pixels, width, height, width * 4, 1.),
                "{id} failed"
            );
            if let Some(dir) = std::env::var_os("MINECRAFTUI_CAPTURE_DIR") {
                std::fs::write(
                    std::path::PathBuf::from(dir).join(format!("combo-{id}-{width}-{height}.rgba")),
                    &pixels,
                )
                .unwrap();
            }
        }
    }
}

/** 使用真实坐标操作 Gallery，语义只负责定位。 */
fn press(gallery: &mut Gallery, node: &minecraftui::SemanticNode, now: &mut u64) {
    use minecraftui::Pointer;
    let bounds = node.bounds;
    let (x, y) = (
        bounds.x + bounds.width * 0.5,
        bounds.y + bounds.height * 0.5,
    );
    *now += 30;
    gallery.window.pointer_at(Pointer::Down { x, y }, *now);
    *now += 20;
    gallery.window.pointer_at(Pointer::Up { x, y }, *now);
    *now += 24;
    gallery.window.tick(*now);
}

/** 按标签查询已挂载目标。 */
fn tagged(gallery: &Gallery, tag: &str) -> minecraftui::SemanticNode {
    gallery
        .window
        .scene()
        .semantics()
        .into_iter()
        .find(|node| {
            node.tags.iter().any(|name| name == tag)
                && node.role != minecraftui::SemanticRole::Group
                && node.bounds.height > 0.
        })
        .unwrap_or_else(|| panic!("missing visible tag {tag}"))
}

/** 记录当前展示页面的绘制结果。 */
fn capture(gallery: &mut Gallery, name: &str, width: usize, height: usize, now: u64) {
    let Some(output) = std::env::var_os("MINECRAFTUI_CAPTURE_DIR") else {
        return;
    };
    let commands = gallery
        .window
        .with_prepared_frame(now, |_, commands| commands.to_vec());
    let mut pixels = vec![0; width * height * 4];
    assert!(Renderer::new().draw(&commands, &mut pixels, width, height, width * 4, 1.));
    std::fs::write(
        std::path::PathBuf::from(output).join(format!("{name}-{width}-{height}.rgba")),
        pixels,
    )
    .unwrap();
}

/** 检查目标文字是否出现在可见区域。 */
fn label_visible(gallery: &mut Gallery, fragment: &str, now: u64) -> bool {
    gallery
        .window
        .with_prepared_frame(now, |_, commands| commands.to_vec())
        .iter()
        .any(|command| match command {
            minecraftui::Command::LabelText { text, .. }
            | minecraftui::Command::StyledText { text, .. } => text.contains(fragment),
            _ => false,
        })
}

/** 检查自定义行只发出一次事件且读取时保留状态。 */
#[test]
fn custom_view_rows_send_one_event_and_keep_state_while_reading() {
    for (width, height, scale) in [(1120, 820, 1.), (390, 820, 1.25)] {
        let mut gallery = Gallery::new();
        open(&mut gallery, "combinations", width, height, scale);
        let mut now = 16;
        gallery.window.tick(now);
        let row = |gallery: &Gallery, label: &str| {
            gallery
                .window
                .scene()
                .semantics()
                .into_iter()
                .find(|n| n.label == label && n.role == minecraftui::SemanticRole::Switch)
                .unwrap()
        };
        let first = row(&gallery, "好友上线");
        press(&mut gallery, &first, &mut now);
        assert_eq!(row(&gallery, "好友上线").checked, Some(false));
        assert_eq!(row(&gallery, "下载完成").checked, Some(false));
        assert!(label_visible(&mut gallery, "父级收到 1 次事件", now));
        assert!(gallery.window.take_sound().is_some());
        assert!(gallery.window.take_sound().is_none());
        let details = tagged(&gallery, "details");
        press(&mut gallery, &details, &mut now);
        assert_eq!(
            gallery
                .window
                .scene()
                .bounds_by_tag("notification-description")
                .len(),
            1
        );
        assert_eq!(row(&gallery, "好友上线").checked, Some(false));
        assert!(label_visible(&mut gallery, "父级收到 2 次事件", now));
        assert!(gallery.window.take_sound().is_some());
        assert!(gallery.window.take_sound().is_none());
        capture(&mut gallery, "events", width, height, now);
        let compact = tagged(&gallery, "compact");
        press(&mut gallery, &compact, &mut now);
        assert!(label_visible(&mut gallery, "父级收到 2 次事件", now));
        assert_eq!(row(&gallery, "好友上线").checked, Some(false));
        let compact = tagged(&gallery, "compact");
        press(&mut gallery, &compact, &mut now);
        let source = tagged(
            &gallery,
            if width > 700 {
                "open-source"
            } else {
                "open-definition"
            },
        );
        press(&mut gallery, &source, &mut now);
        capture(&mut gallery, "source", width, height, now);
        assert!(
            gallery
                .window
                .scene()
                .semantics()
                .into_iter()
                .any(|node| node.tags.contains(&"source-reader".to_owned()))
        );
        assert!(gallery.window.key(minecraftui::Key::Escape));
        now += 32;
        gallery.window.tick(now);
        assert!(label_visible(&mut gallery, "父级收到 2 次事件", now));
        let reset = tagged(&gallery, "reset-example");
        press(&mut gallery, &reset, &mut now);
        assert!(label_visible(&mut gallery, "父级收到 0 次事件", now));
        assert_eq!(row(&gallery, "好友上线").checked, Some(true));
        assert!(
            gallery
                .window
                .scene()
                .bounds_by_tag("notification-description")
                .is_empty()
        );
    }
}

/** 验证两种窗口尺寸的对话框复用同一音频表单。 */
#[test]
fn custom_dialog_uses_the_same_audio_form_in_both_sizes() {
    for (width, height, scale) in [(1120, 820, 1.), (390, 820, 1.25)] {
        let mut gallery = Gallery::new();
        open(&mut gallery, "combinations", width, height, scale);
        let mut now = select_example(&mut gallery, 2, width, height, 0) + 120;
        gallery.window.tick(now);
        let edit = tagged(&gallery, "edit-audio");
        press(&mut gallery, &edit, &mut now);
        capture(&mut gallery, "custom-audio", width, height, now);
        assert!(
            gallery
                .window
                .scene()
                .semantics()
                .iter()
                .any(|node| node.role == minecraftui::SemanticRole::Slider)
        );
        assert!(gallery.window.key(minecraftui::Key::Escape));
        now += 24;
        gallery.window.tick(now);
        assert!(label_visible(&mut gallery, "50%", now));
    }
}

/** 从总览输入类型名、打开详情、试用其组合示例，检查返回路径与应用恢复。 */
#[test]
fn catalog_to_view_and_back_with_saved_navigation() {
    let mut gallery = Gallery::new();
    let mut now = 16;
    open(&mut gallery, "component_overview", 1120, 820, 1.);
    gallery.window.tick(now);
    let query = tagged(&gallery, "catalog-query");
    press(&mut gallery, &query, &mut now);
    assert!(gallery.window.input_text("minecraftswitch"));
    now += 32;
    assert!(label_visible(&mut gallery, "1 个控件", now));
    assert!(
        gallery
            .window
            .scene()
            .bounds_by_tag("details-MinecraftSlider")
            .is_empty()
    );
    let switch = tagged(&gallery, "details-MinecraftSwitch");
    press(&mut gallery, &switch, &mut now);
    assert_eq!(gallery.state.navigation_snapshot().page, "MinecraftSwitch");
    let example = tagged(&gallery, "view-mods");
    press(&mut gallery, &example, &mut now);
    assert_eq!(gallery.state.navigation_snapshot().example, "mods");
    let compact = tagged(&gallery, "compact");
    press(&mut gallery, &compact, &mut now);
    let related = tagged(&gallery, "related-MinecraftSwitch");
    press(&mut gallery, &related, &mut now);
    let saved = gallery.state.navigation_snapshot();
    assert!(saved.from_example && !saved.compact_example);
    let mut restored = Gallery::new();
    restored.state.restore_navigation(
        minecraftui_gallery::GalleryNavigation::decode(&saved.encode()).unwrap(),
    );
    restored.window.resize(1120., 820.);
    restored.window.tick(now);
    let back = tagged(&restored, "back-to-view");
    press(&mut restored, &back, &mut now);
    let route = restored.state.navigation_snapshot();
    assert_eq!(
        (route.page.as_str(), route.example.as_str()),
        ("combinations", "mods")
    );
    assert!(!route.from_example && !route.compact_example);
    assert!(label_visible(&mut restored, "Forest", now));
}

/** 检查窄屏搜索无结果时重置操作仍然可用。 */
#[test]
fn empty_search_keeps_a_working_reset_on_narrow_screens() {
    let mut gallery = Gallery::new();
    let mut now = 16;
    open(&mut gallery, "component_overview", 390, 820, 1.25);
    gallery.window.tick(now);
    let query = tagged(&gallery, "catalog-query");
    press(&mut gallery, &query, &mut now);
    assert!(gallery.window.input_text("no-matching-widget"));
    now += 32;
    assert!(label_visible(&mut gallery, "没有匹配的控件", now));
    let clear = tagged(&gallery, "catalog-clear");
    press(&mut gallery, &clear, &mut now);
    assert!(label_visible(&mut gallery, "75 个控件", now));
}

/** 核对小型横屏与大窗口的首屏和紧凑导航布局。 */
#[test]
fn first_view_and_compact_navigation_fit_small_landscape_and_large_windows() {
    for (width, height, font, locale) in [
        (320, 700, 1.25, "zh-Hans"),
        (730, 365, 1., "en"),
        (390, 844, 1.25, "en"),
        (1440, 940, 1., "en"),
    ] {
        let mut gallery = Gallery::new();
        let mut state = gallery.state.navigation_snapshot();
        state.page = "combinations".into();
        state.language = locale.to_owned();
        gallery.state.restore_navigation(state);
        gallery.window.scene_mut().set_font_scale(font);
        gallery.window.resize(width as f32, height as f32);
        gallery.window.tick(16);
        capture(&mut gallery, "adapt", width, height, 16);
        let wide = width >= 1000;
        assert_eq!(
            gallery.window.scene().bounds_by_tag("example").is_empty(),
            wide
        );
        assert_eq!(
            gallery.window.scene().bounds_by_tag("case-grid").is_empty(),
            !wide
        );
        let mut tags = vec!["reset-example".to_owned(), "compact".to_owned()];
        if wide {
            tags.extend(EXAMPLE_IDS.map(|id| format!("pick-{id}")));
        } else {
            tags.extend(["combo_prev", "combo_next", "example"].map(str::to_owned));
        }
        for tag in tags {
            let b = tagged(&gallery, &tag).bounds;
            assert!(
                b.x >= 0. && b.x + b.width <= width as f32 + 0.01 && b.height >= 28.,
                "{width} {tag} {b:?}"
            );
        }
    }
}

/** 真实点击前后按钮，跨过首尾后选择器、示例状态和恢复快照需要一致。 */
#[test]
fn compact_arrows_wrap_and_restore_the_active_view() {
    let mut gallery = Gallery::new();
    let mut now = 10;
    open(&mut gallery, "combinations", 390, 820, 1.25);
    gallery.window.tick(now);
    for (tag, expected) in [
        ("combo_prev", "search"),
        ("combo_next", "notifications"),
        ("combo_next", "controls"),
    ] {
        let button = tagged(&gallery, tag);
        press(&mut gallery, &button, &mut now);
        assert_eq!(gallery.state.navigation_snapshot().example, expected);
        assert!(
            !gallery
                .window
                .scene()
                .bounds_by_tag(&format!("{expected}-0"))
                .is_empty()
        );
    }
    let mut restored = Gallery::new();
    restored
        .state
        .restore_navigation(gallery.state.navigation_snapshot());
    restored.window.resize(1120., 820.);
    restored.window.tick(now);
    assert_eq!(tagged(&restored, "pick-controls").checked, Some(true));
    assert!(restored.window.scene().bounds_by_tag("example").is_empty());
}

/** 调整窗口尺寸不应丢失操作结果，点开源码也不能替换示例。 */
#[test]
fn resizing_a_live_case_keeps_local_state_and_selection() {
    let mut gallery = Gallery::new();
    open(&mut gallery, "combinations", 1120, 820, 1.);
    let mut now = 16;
    gallery.window.tick(now);
    let target = tagged(&gallery, "details");
    press(&mut gallery, &target, &mut now);
    for (width, height) in [(390., 820.), (730., 365.), (1120., 820.)] {
        gallery.window.resize(width, height);
        now += 64;
        gallery.window.tick(now);
        assert_eq!(
            gallery
                .window
                .scene()
                .bounds_by_tag("notification-description")
                .len(),
            1,
            "{width}x{height}"
        );
        assert_eq!(gallery.state.navigation_snapshot().example, "notifications");
    }
    assert!(label_visible(&mut gallery, "父级收到 1 次事件", now));
}

/** 验证虚拟列表跳转后恢复首个可见的业务键。 */
#[test]
fn virtual_page_jumps_and_restores_the_first_visible_business_key() {
    let mut gallery = Gallery::new();
    open(&mut gallery, "MinecraftVirtualScroll", 1120, 820, 1.);
    let mut now = 50;
    gallery.window.tick(now);
    let jump = tagged(&gallery, "jump-300");
    press(&mut gallery, &jump, &mut now);
    let at = gallery.window.scene().bounds_by_tag("biome-300");
    assert_eq!(at.len(), 1);
    assert!(gallery.window.scene().bounds_by_tag("biome-0").is_empty());
    let saved = gallery.state.navigation_snapshot().encode();
    assert!(saved.contains("biome-300"), "{saved}");
    drop(gallery);
    let mut restored = Gallery::new();
    restored
        .state
        .restore_navigation(minecraftui_gallery::GalleryNavigation::decode(&saved).unwrap());
    restored.window.resize(1120., 820.);
    restored.window.tick(0);
    assert_eq!(
        restored.window.scene().bounds_by_tag("biome-300"),
        at,
        "before {saved} after {} begin {:?}",
        restored.state.navigation_snapshot().encode(),
        restored.window.scene().bounds_by_tag("biome-0")
    );
    capture(&mut restored, "lazy-restored", 1120, 820, 40);
    restored.window.resize(390., 820.);
    restored.window.tick(70);
    assert_eq!(restored.window.scene().bounds_by_tag("biome-300").len(), 1);
    let active = tagged(&restored, "jump-300").bounds;
    assert!(
        active.x >= 0. && active.width >= 80. && active.x + active.width <= 390.,
        "{active:?}"
    );
    capture(&mut restored, "lazy-restored", 390, 820, 90);
}

/** 拖动后旋转到横屏。普通字号应同时看见四个滑块和所有操作，桌面与移动端共用一个编辑会话。 */
#[test]
fn short_landscape_dialog_keeps_the_draft_and_actions_visible() {
    use minecraftui::{Pointer, SemanticRole};
    let mut gallery = Gallery::new();
    open(&mut gallery, "combinations", 390, 820, 1.);
    let mut now = select_example(&mut gallery, 2, 390, 820, 0) + 120;
    gallery.window.tick(now);
    let edit = tagged(&gallery, "edit-audio");
    press(&mut gallery, &edit, &mut now);
    let slider = gallery
        .window
        .scene()
        .semantics()
        .into_iter()
        .find(|node| node.role == SemanticRole::Slider)
        .unwrap()
        .bounds;
    let y = slider.y + slider.height * 0.5;
    let x = slider.x + slider.width * 0.8;
    gallery.window.pointer_at(
        Pointer::Down {
            x: slider.x + slider.width * 0.5,
            y,
        },
        now + 10,
    );
    gallery.window.pointer_at(Pointer::Move { x, y }, now + 60);
    gallery.window.pointer_at(Pointer::Up { x, y }, now + 90);
    now += 128;
    gallery.window.tick(now);
    let first_percent = |gallery: &Gallery| {
        gallery
            .window
            .scene()
            .semantics()
            .into_iter()
            .find(|node| node.label.ends_with('%'))
            .unwrap()
            .label
    };
    let changed = first_percent(&gallery);
    assert_ne!(changed, "50%");
    gallery.window.resize(820., 390.);
    now += 50;
    gallery.window.tick(now);
    assert_eq!(first_percent(&gallery), changed);
    capture(&mut gallery, "custom-audio-wide", 820, 390, now);
    let nodes = gallery.window.scene().semantics();
    let sliders = nodes
        .iter()
        .filter(|node| node.role == SemanticRole::Slider)
        .collect::<Vec<_>>();
    assert_eq!(sliders.len(), 4);
    assert_eq!(sliders[0].bounds.y, sliders[1].bounds.y);
    for label in ["重置", "取消", "完成"] {
        let action = nodes
            .iter()
            .find(|node| node.label == label)
            .expect("操作应在首屏可点击");
        assert!(
            action.bounds.height >= 40. && action.bounds.y + action.bounds.height <= 390.,
            "{action:?}"
        );
    }
    let confirm = nodes.iter().find(|node| node.label == "完成").unwrap();
    press(&mut gallery, confirm, &mut now);
    gallery.window.resize(390., 820.);
    gallery.window.tick(now + 40);
    assert!(label_visible(&mut gallery, &changed, now + 80));
}

/** 早期快照的按钮计数已淘汰，声音和分段滑块仍可恢复。 */
#[test]
fn gallery_state_restores_older_preferences_without_legacy_counters() {
    let gallery = Gallery::new();
    let old = 1 | (150 << 8) | (23_i64 << 32);
    gallery.state.restore(old);
    assert_eq!(gallery.state.snapshot(), 1 | (100 << 8) | (51 << 16));
    assert_eq!(gallery.window.sound_volume(), 100);
    gallery.state.restore((62 << 8) | (82 << 16));
    assert_eq!(gallery.window.sound_volume(), 0);
    assert_eq!(gallery.state.snapshot(), (62 << 8) | (76 << 16));
}

/** 窗口状态允许局部损坏。已知偏好和有效路由应能分别恢复。 */
#[test]
fn window_state_round_trip_and_partial_recovery() {
    let mut original = Gallery::new();
    open(&mut original, "combinations", 390, 820, 1.);
    let mut route = original.state.navigation_snapshot();
    route.example = "search".into();
    original.state.restore_navigation(route);
    let value = 1 | (31 << 8) | (51 << 16);
    original.state.restore(value);
    let saved = original.state.save_window();

    let fresh = Gallery::new();
    fresh.state.restore_window(&saved);
    assert_eq!(fresh.state.snapshot(), value);
    assert_eq!(fresh.state.navigation_snapshot().example, "search");
    fresh.state.restore_window("0\n99\tfuture");
    assert_eq!(fresh.state.snapshot() & 0xffff, 0);
    assert_eq!(fresh.state.navigation_snapshot().page, "combinations");

    let other = Gallery::new();
    let before = other.state.snapshot();
    other
        .state
        .restore_window(&format!("invalid\n{}", saved.split_once('\n').unwrap().1));
    assert_eq!(other.state.snapshot(), before);
    assert_eq!(other.state.navigation_snapshot().example, "search");
    other.state.restore_window("truncated");
    assert_eq!(other.state.snapshot(), before);
}

/** 总览、组合和详情全部走同一栈，显式开关值和滚动位置同时跨窗口恢复。 */
#[test]
fn navigation_keeps_the_notification_row_and_old_gallery_snapshots() {
    let mut app = Gallery::new();
    let mut now = 50;
    open(&mut app, "component_overview", 1120, 820, 1.);
    app.window.tick(now);
    let entry = tagged(&app, "browse-views");
    press(&mut app, &entry, &mut now);
    let friend = |app: &Gallery| {
        app.window
            .scene()
            .semantics()
            .into_iter()
            .find(|n| n.label == "好友上线" && n.role == minecraftui::SemanticRole::Switch)
            .unwrap()
    };
    let row = friend(&app);
    press(&mut app, &row, &mut now);
    assert_eq!(friend(&app).checked, Some(false));
    /* 保留非零滚动位置，检查切页时两个页面的滚动绑定是否相互覆盖。 */
    app.window.resize(1120., 560.);
    now += 10;
    app.window.tick(now);
    app.window
        .pointer_at(minecraftui::Pointer::Move { x: 450., y: 415. }, now + 1);
    app.window
        .pointer_at(minecraftui::Pointer::Scroll { delta_y: -155. }, now + 2);
    now += 300;
    app.window.tick(now);
    let offset = app.state.navigation_snapshot().content_scroll;
    assert!(offset > 0.);
    let link = tagged(&app, "related-MinecraftSwitch");
    press(&mut app, &link, &mut now);
    let saved = app.state.save_window();
    assert!(saved.contains("\n5\tMinecraftSwitch\t"));
    let mut restored = Gallery::new();
    restored.state.restore_window(&saved);
    restored.window.resize(1120., 560.);
    restored.window.tick(now);
    assert_eq!(restored.state.navigation_snapshot().content_scroll, 0.);
    assert!(restored.window.key(minecraftui::Key::Escape));
    restored.window.tick(now + 1);
    assert_eq!(restored.state.navigation_snapshot().content_scroll, offset);
    assert_eq!(friend(&restored).checked, Some(false));
    assert!(restored.window.key(minecraftui::Key::Escape));
    restored.window.tick(now + 2);
    assert_eq!(
        restored.state.navigation_snapshot().page,
        "component_overview"
    );
    for version in [3, 4] {
        let data = if version == 4 {
            "\t{\"version\":1,\"values\":[]}"
        } else {
            ""
        };
        restored.state.restore_window(&format!(
            "1\n{version}\tMinecraftSwitch\tzh-Hans\t0\t0\t0\t0\tdefault\tnotifications\t1\t1{data}"
        ));
        restored.window.tick(now + 3);
        assert!(restored.state.navigation_snapshot().from_example);
        assert!(restored.window.key(minecraftui::Key::Escape));
        restored.window.tick(now + 4);
        assert_eq!(restored.state.navigation_snapshot().page, "combinations");
        now += 10;
    }
}

/** 全屏侧栏临时遮住详情时，第一次返回只收起侧栏，第二次返回原组合示例。 */
#[test]
fn narrow_navigation_precedes_the_page_stack() {
    let mut gallery = Gallery::new();
    let mut now = 45;
    gallery
        .state
        .restore_window("1\n3\tMinecraftSwitch\tzh-Hans\t0\t0\t0\t0\tdefault\tnotifications\t1\t1");
    gallery.window.resize(390., 820.);
    gallery.window.tick(now);
    let action = |app: &Gallery, label: &str| {
        app.window
            .scene()
            .semantics()
            .into_iter()
            .find(|node| node.label == label)
    };
    let button = action(&gallery, "展开侧边栏").unwrap();
    press(&mut gallery, &button, &mut now);
    assert!(action(&gallery, "收起侧边栏").is_some());
    assert!(gallery.window.key(minecraftui::Key::Escape));
    gallery.window.tick(now + 5);
    assert_eq!(gallery.state.navigation_snapshot().page, "MinecraftSwitch");
    assert!(action(&gallery, "展开侧边栏").is_some());
    assert!(gallery.window.key(minecraftui::Key::Escape));
    gallery.window.tick(now + 10);
    assert_eq!(gallery.state.navigation_snapshot().page, "combinations");
}

/** Inspector 操作真实 Gallery 中的原生指示器，保持业务树与系统语义不变。 */
#[cfg(feature = "inspector")]
#[test]
fn inspector_toolbar_selects_the_native_indicator_in_both_layouts() {
    use minecraftui::{Key, Pointer};
    for (width, height) in [(1120, 820), (390, 820)] {
        let mut gallery = Gallery::new();
        open(&mut gallery, "combinations", width, height, 1.);
        let mut now = 16;
        gallery.window.tick(now);
        let action = gallery
            .window
            .scene()
            .semantics()
            .into_iter()
            .find(|n| n.path.iter().any(|id| id == "inspector"))
            .expect("inspector button");
        press(&mut gallery, &action, &mut now);
        let tool = gallery.window.inspector().unwrap().clone();
        assert!(tool.is_open());
        let _ = gallery.window.commands();
        let info = tool.snapshot().unwrap();
        let indicator = info
            .nodes
            .iter()
            .find(|node| {
                node.name == "MinecraftSwitch" && node.decorative && node.visible.width > 0.
            })
            .expect("switch indicator");
        let x = indicator.visible.x + indicator.visible.width / 2.;
        let y = indicator.visible.y + indicator.visible.height / 2.;
        gallery.window.touch_at(Pointer::Down { x, y }, now + 12);
        gallery.window.touch_at(Pointer::Up { x, y }, now + 35);
        gallery.window.tick(now + 50);
        let _ = gallery.window.commands();
        assert_eq!(tool.selected().unwrap().id, indicator.id);
        let target = tool.target().unwrap();
        assert_eq!(target.role, Some(minecraftui::SemanticRole::Switch));
        assert_eq!(target.checked, Some(true));
        capture(&mut gallery, "inspector", width, height, now + 80);
        assert!(gallery.window.key(Key::Escape));
        assert!(tool.snapshot().is_none());
        assert_eq!(gallery.state.navigation_snapshot().page, "combinations");
    }
}
