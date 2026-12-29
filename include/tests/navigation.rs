/*! 对外导航接口、显式恢复、输入优先级与页面生命周期。 */
use minecraftui::{Key, prelude::*};
use std::{cell::Cell, rc::Rc};

/** 带有参数的测试路由。 */
#[derive(Clone, Debug, PartialEq)]
enum Page {
    /** 顶级路由。 */
    Library,
    /** 带有业务编号的详情。 */
    Detail(/** 详情记录的稳定编号。 */ u32),
}

/** 验证页面标识替换和历史记录上限。 */
#[test]
fn identity_replacement_and_bounded_history() {
    let stack = Navigator::new(Page::Library);
    assert!(!stack.pop());
    let initial = stack.entry_id();
    assert!(stack.push(Page::Detail(41)));
    assert!(!stack.push(Page::Detail(41)));
    stack.state().signal("value", 0_u32).set(9);
    assert!(stack.push(Page::Library));
    assert_ne!(stack.entry_id(), initial);
    stack.replace(Page::Detail(42));
    assert_eq!(stack.previous(), Some(Page::Detail(41)));
    assert_eq!(stack.state().signal("value", 1_u32).get(), 1);
    let saved = stack
        .snapshot(|route| {
            Some(match route {
                Page::Library => "list".into(),
                Page::Detail(id) => id.to_string(),
            })
        })
        .unwrap();
    let restored = Navigator::restore(&saved, |value| match value {
        "list" => Some(Page::Library),
        value => Some(Page::Detail(value.parse().ok()?)),
    })
    .unwrap();
    assert_eq!(restored.routes(), stack.routes());
    assert_ne!(stack.entry_id(), restored.entry_id());
    assert!(restored.pop());
    assert_eq!(restored.state().signal("value", 0_u32).get(), 9);
    assert!(restored.pop());
    assert!(!restored.pop());
    for bad in [
        "[]",
        "[1]",
        "[2,[]]",
        "[1,[\"x\",{}]]",
        &"x".repeat(131_073),
        &saved,
    ] {
        assert!(!stack.restore_history(bad, |_| None));
        assert_eq!(stack.current(), Page::Detail(42));
    }
    assert!(stack.snapshot(|_| None).is_none());
    for i in 0..65 {
        stack.push(Page::Detail(i));
    }
    assert!(stack.snapshot(|_| Some("item".into())).is_none());
    stack.reset(Page::Library);
    assert_eq!(stack.routes(), [Page::Library]);
    assert_ne!(stack.entry_id(), initial);
}

/** 检查返回时恢复原焦点并仅丢弃临时状态。 */
#[test]
fn back_restores_the_original_focus_and_drops_only_transient_state() {
    let mut ui = Ui::new();
    let nav = Navigator::new(Page::Library);
    let unloaded = Rc::new(Cell::new(0));
    let events = unloaded.clone();
    let dependency = Signal::new(0_u32);
    let value = dependency.clone();
    let render_count = Rc::new(Cell::new(0));
    let count = render_count.clone();
    ui.navigation_with(&nav, move |ui, route, nav| {
        let saved = ui.saveable("saved", 1_u32);
        let temporary = ui.state(2_u32);
        if route == Page::Library {
            let _ = value.get();
            count.set(count.get() + 1);
            let events = events.clone();
            ui.on_unmount(move || events.set(events.get() + 1));
            ui.button(format!("{}:{}", saved.get(), temporary.get()))
                .test_tag("open")
                .on_activate(move |_| {
                    saved.set(5);
                    temporary.set(8);
                    nav.push(Page::Detail(1));
                });
        } else {
            assert_eq!(saved.get(), 1);
            ui.button("detail").test_tag("detail");
        }
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 410.,
        height: 400.,
        ..Default::default()
    });
    scene.tick(1);
    assert!(scene.key(Key::Tab));
    assert!(scene.key(Key::Enter));
    scene.tick(2);
    assert_eq!(nav.current(), Page::Detail(1));
    assert!(scene.bounds_by_tag("open").is_empty());
    assert_eq!(unloaded.get(), 1);
    let before = render_count.get();
    dependency.set(99);
    scene.tick(3);
    assert_eq!(render_count.get(), before);
    assert!(scene.key(Key::Escape));
    scene.tick(4);
    assert_eq!(nav.current(), Page::Library);
    assert!(
        scene
            .semantics()
            .iter()
            .any(|node| node.focused && node.label == "5:2")
    );
}

/** 验证模态拦截与嵌套导航每次只消费一次返回。 */
#[test]
fn modal_veto_and_nested_navigation_consume_one_back_at_a_time() {
    let nav = Navigator::new(0_u8);
    let dialog = LayerController::new();
    let layer = dialog.clone();
    let mut ui = Ui::new();
    nav.push(1);
    ui.navigation_with(&nav, move |ui, _, _| {
        let layer = layer.clone();
        ui.navigation(false, move |ui, opened, nested| {
            if opened {
                ui.text("Nested").test_tag("nested");
                ui.cover(&layer, |ui| {
                    ui.button("Hold").height(40.);
                })
                .width(200.)
                .on_close_request(|_| false);
            } else {
                ui.button("Open").on_activate(move |_| {
                    nested.push(true);
                });
            }
        });
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 360.,
        height: 360.,
        ..Default::default()
    });
    scene.tick(1);
    assert!(scene.key(Key::Tab));
    assert!(scene.key(Key::Enter));
    scene.tick(2);
    dialog.open();
    scene.tick(3);
    assert!(scene.key(Key::Escape));
    assert!(dialog.is_open());
    assert!(nav.can_pop());
    dialog.close();
    scene.tick(4);
    assert!(!scene.bounds_by_tag("nested").is_empty());
    assert!(scene.key(Key::Escape));
    scene.tick(5);
    assert!(scene.bounds_by_tag("nested").is_empty());
    assert!(nav.can_pop());
    assert!(scene.key(Key::Escape));
    scene.tick(6);
    assert!(!nav.can_pop());
}
/** 空白详情也要允许系统返回，隐藏的页面不应截获返回。 */
#[test]
fn back_from_an_empty_page_ignores_a_hidden_sibling() {
    let nav = Navigator::new(0_u8);
    let hidden = Navigator::new(0_u8);
    nav.push(1);
    hidden.push(1);
    let mut ui = Ui::new();
    ui.navigation_with(&nav, |_, _, _| {});
    ui.navigation_with(&hidden, |ui, _, _| {
        ui.text("hidden");
    })
    .visible(false);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 320.,
        height: 410.,
        ..Default::default()
    });
    scene.tick(10);
    assert!(scene.key(Key::Escape));
    assert_eq!(nav.current(), 0);
    assert_eq!(hidden.current(), 1);
}

/** 编辑焦点优先，临时面板可放行或拦截单次返回，逐层退到页面。 */
#[test]
fn temporary_panels_can_defer_back_to_an_ancestor() {
    let nav = Navigator::new(0_u8);
    nav.push(1);
    let count = Signal::new(0);
    let calls = count.clone();
    let mut ui = Ui::new();
    ui.navigation_with(&nav, move |ui, _, _| {
        let calls = calls.clone();
        ui.column().on_back(move || calls.set(1)).content(|ui| {
            ui.row().on_back(|| false).content(|ui| {
                ui.text_field().width(220.);
            });
        });
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 400.,
        height: 400.,
        ..Default::default()
    });
    scene.tick(10);
    assert!(scene.key(Key::Tab));
    assert!(scene.accepts_text());
    assert!(scene.key(Key::Escape));
    assert!(!scene.accepts_text());
    assert_eq!(count.get(), 0);
    assert!(scene.key(Key::Escape));
    assert_eq!(count.get(), 1);
    assert!(nav.can_pop());
    assert!(scene.key(Key::Escape));
    assert!(!nav.can_pop());
}
