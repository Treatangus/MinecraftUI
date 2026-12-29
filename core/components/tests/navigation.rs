/*! 通过真实 Scene 派发事件，避免只测试组件构造参数。 */
use minecraftui_components::*;
use minecraftui_runtime::{Binding, Bounds, Key, Layout, Node, Pointer, Scene, Signal, Sound};
use std::{cell::Cell, rc::Rc};

/** 布局导航控件并更新命中区域。 */
fn layout(scene: &mut Scene) {
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 480.,
        height: 480.,
    });
}
/** 模拟点击指定导航目标。 */
fn click(scene: &mut Scene, x: f32, y: f32) {
    scene.pointer(Pointer::Down { x, y });
    scene.pointer(Pointer::Up { x, y });
    layout(scene);
}
/** 在给定坐标派发点击事件。 */
fn click_at(scene: &mut Scene, path: &[&str]) {
    let b = scene
        .bounds_for(path)
        .unwrap_or_else(|| panic!("missing {path:?}"));
    assert!(b.width > 0. && b.height > 0., "{b:?}");
    click(scene, b.x + b.width * 0.5, b.y + b.height * 0.5);
}

/** 选择标记只负责显示。无论是否显示标记，整行都只产生一个操作目标和一次选择。 */
#[test]
fn list_indicators_keep_one_target_one_change_and_one_feedback() {
    use minecraftui_runtime::SemanticRole;
    for (mode, role) in [
        (MinecraftListMode::Single, SemanticRole::Radio),
        (MinecraftListMode::Multiple, SemanticRole::Checkbox),
    ] {
        for visible in [true, false] {
            let changes = Rc::new(Cell::new(0));
            let calls = changes.clone();
            let list = MinecraftList::new(vec![MinecraftListItem::new("pack", "Pack")])
                .mode(mode)
                .show_indicator(visible)
                .on_change(move |event| {
                    assert_eq!(event.selection, ["pack"]);
                    calls.set(calls.get() + 1);
                });
            let mut scene = Node::component("list", Layout::default(), list).mount();
            layout(&mut scene);
            let targets = |scene: &Scene| {
                scene
                    .semantics()
                    .into_iter()
                    .filter(|node| node.role == role)
                    .collect::<Vec<_>>()
            };
            let before = targets(&scene);
            assert_eq!(before.len(), 1);
            assert_eq!(before[0].checked, Some(false));
            let rect = before[0].bounds;
            click(&mut scene, rect.x + 20., rect.y + rect.height * 0.5);
            assert_eq!(changes.get(), 1);
            assert_eq!(targets(&scene)[0].checked, Some(true));
            assert!(scene.take_sound().is_some());
            assert_eq!(scene.take_sound(), None);
        }
    }
}

/** 验证可展开行的内部选择与父项激活彼此独立。 */
#[test]
fn expandable_row_keeps_nested_selection_and_parent_activation_independent() {
    let open = Signal::new(false);
    let parent = Signal::new("sibling".to_owned());
    let disabled = Signal::new(false);
    let activations = Signal::new(0);
    let hits = activations.clone();
    let group = MinecraftListItem::new("worlds", "Worlds")
        .leading_icon("world")
        .description("Pick a world")
        .bind_expanded(open.clone())
        .expanded_content(|ui| {
            ui.list()
                .items(vec![
                    MinecraftListItem::new("a", "First"),
                    MinecraftListItem::new("b", "Second"),
                ])
                .default_selection(Some("a".into()))
                .test_tag("choices");
        });
    let list = MinecraftList::new(vec![group, MinecraftListItem::new("sibling", "Settings")])
        .divider(MinecraftListDivider::Full)
        .disabled(Binding::derive({
            let disabled = disabled.clone();
            move || disabled.get()
        }))
        .bind_selection(parent.clone())
        .on_activate(move |_| {
            hits.set(hits.peek() + 1);
        });
    let mut scene = Node::component("list", Layout::default(), list).mount();
    layout(&mut scene);
    let header = ["list", "items", "worlds", "row", "header"];
    let select = |scene: &mut Scene, id: &str| {
        let bounds = scene.bounds_in_tag("choices", &["items", id]).unwrap();
        click(
            scene,
            bounds.x + bounds.width / 2.,
            bounds.y + bounds.height / 2.,
        );
    };
    let checked = |scene: &Scene| {
        scene
            .semantics()
            .into_iter()
            .find(|n| n.label == "Second" && n.tags.iter().any(|tag| tag == "choices"))
            .and_then(|n| n.checked)
    };
    let sibling_top = |scene: &Scene| scene.bounds_for(&["list", "items", "sibling"]).unwrap().y;
    let closed_height = sibling_top(&scene);
    assert_eq!(checked(&scene), None);
    scene.key(Key::Tab);
    scene.key(Key::Enter);
    layout(&mut scene);
    assert!(open.peek());
    assert!(sibling_top(&scene) > closed_height);
    assert_eq!(checked(&scene), Some(false));
    assert_eq!(scene.take_sound(), Some(Sound::Click));
    select(&mut scene, "b");
    assert_eq!(checked(&scene), Some(true));
    assert_eq!(scene.take_sound(), Some(Sound::Click));
    assert_eq!(scene.take_sound(), None);
    assert!(open.peek());
    click_at(&mut scene, &header);
    assert!(!open.peek());
    assert_eq!(sibling_top(&scene), closed_height);
    assert_eq!(checked(&scene), None);
    click_at(&mut scene, &header);
    assert_eq!(checked(&scene), Some(true));
    disabled.set(true);
    layout(&mut scene);
    click_at(&mut scene, &header);
    select(&mut scene, "a");
    assert!(open.peek());
    assert_eq!(checked(&scene), None);
    disabled.set(false);
    layout(&mut scene);
    assert_eq!(checked(&scene), Some(true));
    assert_eq!(parent.peek(), "sibling");
    assert_eq!(activations.peek(), 0);
}

/** 检查列表分隔线和立体边线为上下内容预留空间。 */
#[test]
fn list_dividers_and_bevels_have_space_above_and_below_the_contents() {
    for style in [MinecraftListStyle::Flat, MinecraftListStyle::Raised] {
        let list = MinecraftList::new(vec![
            MinecraftListItem::new("a", "Music")
                .leading_icon("world")
                .description("Background music"),
            MinecraftListItem::new("b", "Open").leading_icon("world"),
        ])
        .style(style)
        .divider(MinecraftListDivider::Full);
        let mut scene = Node::component("list", Layout::default(), list).mount();
        scene.layout(Bounds {
            width: 210.,
            height: 480.,
            ..Default::default()
        });
        let row = scene.bounds_for(&["list", "items", "a"]).unwrap();
        let labels = scene
            .bounds_for(&["list", "items", "a", "contents", "labels"])
            .unwrap();
        let single = scene.bounds_for(&["list", "items", "b"]).unwrap();
        let icon = scene
            .bounds_for(&["list", "items", "b", "contents", "left"])
            .unwrap();
        let frame = if style == MinecraftListStyle::Raised {
            4.
        } else {
            0.
        };
        let divider = if style == MinecraftListStyle::Flat {
            4.
        } else {
            0.
        };
        assert!(labels.y - row.y >= 8. + frame);
        assert!(row.y + row.height - labels.y - labels.height >= 8. + frame + divider);
        assert!(icon.y - single.y >= 8. + frame);
        assert!(single.y + single.height - icon.y - icon.height >= 8. + frame);
    }
}

/** 验证嵌套选择、清空与标题拥有独立的点击区域。 */
#[test]
fn nested_selection_clear_and_header_have_independent_hit_areas() {
    let open = Signal::new(true);
    let selection = Signal::new(None::<String>);
    let changes = Rc::new(Cell::new(0));
    let clear = selection.clone();
    let read = selection.clone();
    let write = selection.clone();
    let counter = changes.clone();
    let panel = MinecraftExpansionPanel::new()
        .title("Forge")
        .bind_open(open.clone())
        .summary(Binding::derive(move || read.get().unwrap_or_default()))
        .actions(move || {
            let clear = clear.clone();
            vec![Node::component(
                "clear",
                Layout::default().with_width(48.),
                MinecraftButton::new("X").on_activate(move |_| {
                    clear.set(None);
                }),
            )]
        })
        .content(move || {
            let count = counter.clone();
            vec![Node::component(
                "versions",
                Layout::default(),
                MinecraftList::new(vec![
                    MinecraftListItem::new("one", "1"),
                    MinecraftListItem::new("two", "2"),
                ])
                .bind_selection(write.clone())
                .on_change(move |_| count.set(count.get() + 1)),
            )]
        });
    let mut scene = Node::component("panel", Layout::default(), panel).mount();
    layout(&mut scene);
    let path = ["panel", "content", "body", "versions", "items", "two"];
    click_at(&mut scene, &path);
    click_at(&mut scene, &path);
    assert!(open.get());
    assert_eq!(selection.get().as_deref(), Some("two"));
    assert_eq!(changes.get(), 1);
    click(&mut scene, 35., 14.);
    assert!(!open.get());
    click(&mut scene, 35., 14.);
    assert!(open.get());
    assert_eq!(selection.get().as_deref(), Some("two"));
    click_at(
        &mut scene,
        &["panel", "content", "header", "row", "actions", "clear"],
    );
    assert!(open.get());
    assert!(selection.get().is_none());
    assert_eq!(changes.get(), 1);
}

/** 验证关闭操作只发送请求，移除页签后才重新选择。 */
#[test]
fn close_is_a_request_and_reselection_happens_after_removal() {
    let visible = Signal::new(true);
    let selected = Signal::new("a".to_string());
    let request = Signal::new(String::new());
    let sink = request.clone();
    let tabs = MinecraftTabs::new(vec![
        MinecraftTabItem::new("a", "A"),
        MinecraftTabItem::new("b", "B").closable(true).visible({
            let shown = visible.clone();
            Binding::derive(move || shown.get())
        }),
        MinecraftTabItem::new("c", "C"),
    ])
    .item_gap(0.)
    .width_mode(MinecraftTabWidthMode::Equal)
    .bind_selection(selected.clone())
    .on_close_request(move |key| {
        sink.set(key);
    });
    let mut scene = Node::component("tabs", Layout::default(), tabs).mount();
    layout(&mut scene);
    click(&mut scene, 310., 16.);
    assert_eq!(request.get(), "b");
    assert_eq!(selected.get(), "a");
    click(&mut scene, 207., 16.);
    assert_eq!(selected.get(), "b");
    request.set(String::new());
    scene.key(Key::Delete);
    assert_eq!(request.get(), "b");
    assert_eq!(selected.get(), "b");
    visible.set(false);
    layout(&mut scene);
    assert_eq!(selected.get(), "c");
}

/** 核对对话框在关闭前检查请求。 */
#[test]
fn dialog_requests_are_checked_before_dismissal() {
    let open = Signal::new(true);
    let allow = Signal::new(false);
    let allowed = allow.clone();
    let last = Signal::new(None);
    let event = last.clone();
    let closed = Signal::new(0);
    let count = closed.clone();
    let dialog = MinecraftDialog::new(open.clone(), (480., 480.))
        .fullscreen(true)
        .title("Unsaved")
        .header_padding(8.)
        .actions_alignment(minecraftui_runtime::MainAxisAlignment::End)
        .on_close_request(move |reason| {
            event.set(Some(reason));
            allowed.peek()
        })
        .on_dismiss(move || {
            count.set(count.peek() + 1);
        });
    let mut scene = Node::component("trigger", Layout::default(), dialog).mount();
    layout(&mut scene);
    let dialog_path = scene
        .semantics()
        .into_iter()
        .find(|node| node.role == minecraftui_runtime::SemanticRole::Button)
        .unwrap()
        .path;
    let mut surface = dialog_path.iter().map(String::as_str).collect::<Vec<_>>();
    surface.truncate(surface.iter().position(|part| *part == "dialog").unwrap() + 1);
    let body = scene.bounds_for(&surface).unwrap();
    assert_eq!((body.width, body.height), (480., 480.));
    scene.key(Key::Escape);
    layout(&mut scene);
    assert!(open.peek());
    assert_eq!(last.peek(), Some(MinecraftDialogCloseReason::Escape));
    assert_eq!(closed.peek(), 0);
    allow.set(true);
    click_at(
        &mut scene,
        &dialog_path.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(last.peek(), Some(MinecraftDialogCloseReason::CloseButton));
    assert!(!open.peek());
    assert_eq!(closed.peek(), 1);
}

/** 验证平面菜单跳过标题和分隔线且一次退出即可关闭。 */
#[test]
fn flat_menu_skips_headers_and_dividers_and_closes_with_one_escape() {
    let open = Signal::new(false);
    let checked = Signal::new(false);
    let choice = Signal::new("a".to_owned());
    let presses = Signal::new(0);
    let calls = presses.clone();
    let menu = MinecraftMenu::new(open.clone())
        .close_on_content_click(false)
        .items(vec![
            MinecraftMenuItem::header("Display"),
            MinecraftMenuItem::divider(),
            MinecraftMenuItem::checkbox("Vsync", checked.clone()),
            MinecraftMenuItem::radio("Vulkan", "b", choice.clone()),
            MinecraftMenuItem::new("Reset")
                .danger(true)
                .shortcut("Ctrl+R")
                .on_activate(move |_| {
                    calls.set(calls.peek() + 1);
                }),
        ]);
    let mut scene = Node::component("menu", Layout::default(), menu).mount();
    layout(&mut scene);
    scene.key(Key::Tab);
    scene.key(Key::Enter);
    layout(&mut scene);
    assert!(open.peek());
    scene.key(Key::Enter);
    layout(&mut scene);
    assert!(checked.peek());
    assert!(open.peek());
    scene.key(Key::Down);
    scene.key(Key::Enter);
    layout(&mut scene);
    assert_eq!(choice.peek(), "b");
    scene.key(Key::Down);
    scene.key(Key::Right);
    layout(&mut scene);
    assert_eq!(presses.peek(), 0);
    scene.key(Key::Enter);
    layout(&mut scene);
    assert_eq!(presses.peek(), 1);
    assert!(open.peek());
    scene.key(Key::Escape);
    layout(&mut scene);
    assert!(!open.peek());
}

/** 检查可点击卡片保留子项命中，状态标签不响应点击。 */
#[test]
fn clickable_card_preserves_child_targets_and_status_chip_is_passive() {
    let parent = Signal::new(0);
    let button = Signal::new(0);
    let p = parent.clone();
    let b = button.clone();
    let card = MinecraftCard::new()
        .variant(MinecraftCardVariant::Outlined)
        .clickable(true)
        .on_activate(move |_| {
            p.set(p.peek() + 1);
        })
        .content(move || {
            let button = b.clone();
            vec![
                Node::component(
                    "status",
                    Layout::default(),
                    MinecraftChip::new("Ready").compact(true).display_only(true),
                ),
                Node::component(
                    "action",
                    Layout::default(),
                    MinecraftButton::new("Save").on_activate(move |_| {
                        button.set(button.peek() + 1);
                    }),
                ),
            ]
        });
    let mut scene = Node::component("card", Layout::default(), card).mount();
    layout(&mut scene);
    click_at(&mut scene, &["card", "content", "action"]);
    assert_eq!(button.peek(), 1);
    assert_eq!(parent.peek(), 0);
    click_at(&mut scene, &["card", "content", "status"]);
    assert_eq!(parent.peek(), 1);
    assert_eq!(button.peek(), 1);
}

/** 检查分组面板区分数字和同名文本。 */
#[test]
fn grouped_panels_distinguish_a_number_from_its_text() {
    let selected = Signal::new(None);
    let panel = MinecraftExpansionPanels::new()
        .panel(1, MinecraftExpansionPanel::new().title("number"))
        .panel("1", MinecraftExpansionPanel::new().title("text"))
        .bind_open(selected.clone());
    let mut scene = Node::component("root", Layout::default(), panel).mount();
    layout(&mut scene);
    for (key, expected) in [
        ("n:1", MinecraftExpansionValue::Number(1)),
        ("s:1", "1".into()),
    ] {
        click_at(&mut scene, &["root", key, "content", "header"]);
        assert_eq!(selected.peek(), Some(expected));
    }
}

/** 确认禁用面板同时阻止标题与已展开内容的操作。 */
#[test]
fn disabled_panel_blocks_both_caption_and_expanded_controls() {
    let toggle = Signal::new(false);
    let child = toggle.clone();
    let action = Signal::new(0);
    let hits = action.clone();
    let open = Signal::new(true);
    let panel = MinecraftExpansionPanel::new()
        .title("Disabled")
        .bind_open(open.clone())
        .disabled(true)
        .action_icon("mc-cross-white", move |_| {
            hits.set(hits.peek() + 1);
        })
        .content(move || {
            vec![Node::component(
                "row",
                Layout::default(),
                MinecraftSwitch::new("Test").bind_checked(child.clone()),
            )]
        });
    let mut scene = Node::component("root", Layout::default(), panel).mount();
    layout(&mut scene);
    click_at(
        &mut scene,
        &["root", "content", "header", "row", "actions", "action"],
    );
    click_at(&mut scene, &["root", "content", "body", "row"]);
    click(&mut scene, 18., 15.);
    assert!(open.peek());
    assert_eq!(action.peek(), 0);
    assert!(!toggle.peek());
    assert_eq!(scene.take_sound(), None);
}

/** 检查侧栏标题和页脚不会随主体滚动。 */
#[test]
fn sidebar_header_and_footer_stay_outside_the_scrollable_view() {
    let sidebar = MinecraftSidebar::new()
        .display_mode(MinecraftSidebarDisplayMode::Expanded)
        .viewport_height(240.)
        .items(
            (0..18)
                .map(|i| MinecraftListItem::new(i.to_string(), format!("Item {i}")))
                .collect(),
        )
        .header_content(|| {
            vec![Node::component(
                "title",
                Layout::default().with_height(40.),
                MinecraftText::new("Title"),
            )]
        })
        .footer_content(|| {
            vec![Node::component(
                "footer",
                Layout::default().with_height(40.),
                MinecraftText::new("Footer"),
            )]
        });
    let mut scene = Node::component("nav", Layout::default(), sidebar).mount();
    layout(&mut scene);
    let header = scene.bounds_for(&["nav", "sidebar", "header"]).unwrap();
    let footer = scene.bounds_for(&["nav", "sidebar", "footer"]).unwrap();
    let pane = scene.bounds_for(&["nav", "sidebar", "pane"]).unwrap();
    assert_eq!(pane.height, 160.);
    assert!(header.y + header.height <= pane.y);
    assert!(footer.y >= pane.y + pane.height);
}

/** 核对最后一个页签关闭后清空选择和内容。 */
#[test]
fn closing_the_last_tab_clears_selection_and_content() {
    let selected = Signal::new("only".to_owned());
    let visible = Signal::new(true);
    let show = visible.clone();
    let tabs = MinecraftTabs::new(vec![
        MinecraftTabItem::new("only", "Only")
            .closable(true)
            .visible(Binding::derive(move || show.get())),
    ])
    .width_mode(MinecraftTabWidthMode::Equal)
    .bind_selection(selected.clone())
    .on_close_request(move |_| {
        visible.set(false);
    });
    let mut scene = Node::component("tabs", Layout::default(), tabs).mount();
    layout(&mut scene);
    click(&mut scene, 470., 16.);
    assert!(selected.peek().is_empty());
    assert!(scene.bounds_for(&["tabs", "panel:only"]).is_none());
}

/** 区分侧栏项激活与选中值变化。 */
#[test]
fn sidebar_activation_is_distinct_from_a_change() {
    let selected = Signal::new("home".to_owned());
    let hits = Signal::new(0);
    let changes = Signal::new(0);
    let activated = hits.clone();
    let changed = changes.clone();
    let sidebar = MinecraftSidebar::new()
        .items(vec![
            MinecraftListItem::new("home", "Home"),
            MinecraftListItem::new("world", "World"),
        ])
        .bind_selection(selected.clone())
        .on_activate(move |_| {
            activated.set(activated.peek() + 1);
        })
        .on_change(move |_| {
            changed.set(changed.peek() + 1);
        });
    let mut scene = Node::component("nav", Layout::default(), sidebar).mount();
    layout(&mut scene);
    click_at(&mut scene, &["nav", "pane", "items", "items", "home"]);
    assert_eq!((hits.peek(), changes.peek()), (1, 0));
    click_at(&mut scene, &["nav", "pane", "items", "items", "world"]);
    assert_eq!((hits.peek(), changes.peek()), (2, 1));
    assert_eq!(selected.peek(), "world");
}

/** 验证应用栏把次要操作移入菜单并保留键盘来源。 */
#[test]
fn appbar_moves_secondary_controls_to_a_menu_and_preserves_keyboard_source() {
    let received = Signal::new(None);
    let out = received.clone();
    let bar = MinecraftAppBar::new()
        .title("Editor tools")
        .secondary_action("Open", "mc-world", move |src| {
            out.set(Some(src));
        })
        .secondary_action("Add", "mc-plus", |_| {})
        .secondary_action("Settings", "mc-settings", |_| {});
    let mut scene = Node::component("bar", Layout::default(), bar).mount();
    layout(&mut scene);
    assert!(scene.bounds_for(&["bar", "bar", "action:0"]).is_some());
    assert!(scene.bounds_for(&["bar", "bar", "more"]).is_none());
    scene.key(Key::Tab);
    scene.key(Key::Enter);
    assert_eq!(
        received.peek(),
        Some(minecraftui_runtime::InputSource::Keyboard)
    );
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 135.,
        height: 360.,
    });
    let overflow = scene
        .bounds_for(&["bar", "bar", "more"])
        .expect("overflow menu");
    assert!(overflow.width > 0. && overflow.x + overflow.width <= 135.);
}
