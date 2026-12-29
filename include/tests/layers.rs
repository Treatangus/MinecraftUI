/*! 真实锚点跟随、遮罩输入和打开次序。 */
use minecraftui::{Key, LayerDismissReason, Pointer, prelude::*};
use std::{cell::Cell, rc::Rc};

/** 挂载包含浮层的测试场景。 */
fn mount(content: impl FnOnce(&mut Ui)) -> Scene {
    let mut ui = Ui::new();
    content(&mut ui);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 300.,
        height: 250.,
    });
    scene.tick(0);
    scene
}

/** 验证弹出层随锚点平移、翻转及消失。 */
#[test]
fn popup_follows_visual_translation_flips_and_disappears_with_its_anchor() {
    let open = Signal::new(true);
    let layer = LayerController::bind(&open);
    let shift = Signal::new((17., 10.));
    let show = Signal::new(true);
    let mut scene = mount(|ui| {
        ui.popup(&layer, |ui| {
            ui.button("pick").height(56.).test_tag("pick");
        })
        .width(150.);
        ui.button("anchor")
            .width(100.)
            .height(40.)
            .translation(&shift)
            .visible(&show)
            .popup_anchor(&layer)
            .test_tag("anchor");
        ui.text("after").height(20.).test_tag("after");
    });
    assert_eq!(scene.bounds_by_tag("after")[0].y, 40.);
    let popup = scene.bounds_by_tag("pick")[0];
    assert_eq!((popup.x, popup.y, popup.width), (17., 54., 150.));
    shift.set((190., 200.));
    scene.tick(10);
    let moved = scene.bounds_by_tag("pick")[0];
    assert_eq!((moved.x, moved.y), (150., 140.));
    show.set(false);
    scene.tick(20);
    assert!(
        scene
            .semantics()
            .iter()
            .all(|n| n.label != "pick" || n.bounds.height == 0.)
    );
    assert!(layer.is_open());
    layer.close();
    scene.tick(30);
    assert!(scene.bounds_by_tag("pick").is_empty());
}

/** 检查最新模态层的优先级与声明顺序无关。 */
#[test]
fn newest_modal_wins_independently_of_declaration_order() {
    let first = LayerController::new();
    let second = LayerController::new();
    let counter = Rc::new(Cell::new(0));
    let calls = counter.clone();
    let mut scene = mount(|ui| {
        ui.cover(&first, |ui| {
            ui.button("first").height(40.);
        })
        .width(150.)
        .on_closed(move || calls.set(calls.get() + 1));
        ui.cover(&second, |ui| {
            ui.button("second").height(40.);
        })
        .width(180.);
    });
    second.open();
    scene.tick(1);
    first.open();
    scene.tick(2);
    assert!(scene.key(Key::Escape));
    scene.tick(3);
    assert!(!first.is_open() && second.is_open());
    assert_eq!(counter.get(), 1);
    assert!(scene.key(Key::Escape));
    scene.tick(4);
    assert!(!second.is_open());
    assert_eq!(counter.get(), 1);
}

/** 验证外部按下只关闭顶层，被拒后不传递至下层。 */
#[test]
fn outside_press_closes_only_the_topmost_layer_and_veto_does_not_leak() {
    let parent = Signal::new(true);
    let layer = LayerController::new();
    let inner = layer.clone();
    let allowed = Signal::new(false);
    let guard = allowed.clone();
    let mut scene = mount(|ui| {
        ui.dialog().bind_open(&parent).width(240.).show(move |ui| {
            ui.button("options")
                .width(100.)
                .height(44.)
                .popup_anchor(&inner);
            let guard = guard.clone();
            ui.popup(&inner, |ui| {
                ui.button("detail").height(40.).test_tag("detail");
            })
            .width(120.)
            .on_close_request(move |reason| reason == LayerDismissReason::Escape || guard.get());
        });
    });
    layer.open();
    scene.tick(10);
    assert_eq!(scene.bounds_by_tag("detail").len(), 1);
    let outside = |scene: &mut Scene, time| {
        scene.pointer_at(Pointer::Down { x: 1., y: 1. }, time);
        scene.pointer_at(Pointer::Up { x: 1., y: 1. }, time + 5);
        scene.tick(time + 10);
    };
    outside(&mut scene, 20);
    assert!(layer.is_open() && parent.peek());
    allowed.set(true);
    outside(&mut scene, 40);
    assert!(!layer.is_open() && parent.peek());
    outside(&mut scene, 60);
    assert!(!parent.peek());
}
