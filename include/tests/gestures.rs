/*! 使用真实事件顺序验证点击识别、滚动竞争和单次反馈。 */
use minecraftui::{ActivationKind, Key, Pointer, prelude::*};
use std::{cell::RefCell, rc::Rc};

/** 在固定窗口中布局待测手势目标。 */
fn mount(content: impl FnOnce(&mut Ui)) -> Scene {
    let mut ui = Ui::new();
    content(&mut ui);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 320.,
        height: 440.,
    });
    scene.tick(0);
    scene
}

/** 向手势目标派发鼠标按下和释放。 */
fn mouse_click(scene: &mut Scene, time: u64) {
    scene.pointer_at(Pointer::Down { x: 40., y: 22. }, time);
    scene.pointer_at(Pointer::Up { x: 40., y: 22. }, time + 20);
}

/** 验证点击归属子项且不同设备的观察者均无法干预。 */
#[test]
fn tap_belongs_to_the_child_and_observation_is_read_only_across_devices() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let observers = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    let observed = observers.clone();
    let mut scene = mount(|ui| {
        ui.row()
            .on_activate(|_| panic!("子控件激活时父级不应再次触发"))
            .observe_activation(move |event| observed.borrow_mut().push((event.kind, event.source)))
            .content(|ui| {
                ui.button("inside")
                    .height(48.)
                    .on_activate(move |source| recorded.borrow_mut().push(source));
            });
    });
    mouse_click(&mut scene, 10);
    assert_eq!(events.borrow().len(), 1);
    scene.touch_at(Pointer::Down { x: 42., y: 21. }, 70);
    scene.touch_at(Pointer::Up { x: 42., y: 21. }, 90);
    scene.pen_at(Pointer::Down { x: 46., y: 21. }, 120);
    scene.pen_at(Pointer::Up { x: 46., y: 21. }, 160);
    assert!(scene.key(Key::Enter));
    let node = scene
        .semantics()
        .into_iter()
        .find(|n| n.label == "inside")
        .unwrap();
    assert!(scene.activate_semantic(&node.path));
    let sources = [
        InputSource::Mouse,
        InputSource::Touch,
        InputSource::Pen,
        InputSource::Keyboard,
        InputSource::Accessibility,
    ];
    assert_eq!(&*events.borrow(), &sources);
    assert_eq!(
        &*observers.borrow(),
        &sources.map(|source| (ActivationKind::Activate, source))
    );
    assert_eq!(std::iter::from_fn(|| scene.take_sound()).count(), 5);
}

/** 验证长按替代重复触发且释放时不补发点击。 */
#[test]
fn long_press_replaces_repeat_and_never_fires_an_extra_click() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let click = hits.clone();
    let long = hits.clone();
    let mut scene = mount(|ui| {
        ui.button("hold")
            .height(50.)
            .map_props(|button| button.repeat(true))
            .on_activate(move |_| click.borrow_mut().push("click"))
            .on_long_press(move |_| long.borrow_mut().push("long"));
    });
    scene.touch_at(Pointer::Down { x: 42., y: 22. }, 10);
    scene.tick(410);
    assert!(hits.borrow().is_empty());
    scene.tick(510);
    scene.tick(1200);
    scene.touch_at(Pointer::Up { x: 42., y: 22. }, 1270);
    assert_eq!(hits.borrow().as_slice(), ["long"]);
    assert!(scene.take_sound().is_some());
    assert!(scene.take_sound().is_none());
    scene.touch_at(Pointer::Down { x: 42., y: 22. }, 1300);
    scene.touch_at(Pointer::Cancel, 1400);
    scene.tick(2200);
    assert_eq!(hits.borrow().as_slice(), ["long"]);
    mouse_click(&mut scene, 2400);
    assert_eq!(hits.borrow().as_slice(), ["long", "click"]);
}

/** 核对双击的互斥、取消及目标存活约束。 */
#[test]
fn double_click_is_exclusive_cancelable_and_bound_to_a_live_target() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let present = Signal::new(true);
    let show = present.clone();
    let log = hits.clone();
    let mut scene = mount(|ui| {
        ui.view(move |ui| {
            if !show.get() {
                return;
            }
            let click = log.clone();
            let double = log.clone();
            ui.button("target")
                .height(48.)
                .on_activate(move |_| click.borrow_mut().push("single"))
                .on_double_click(move |_| double.borrow_mut().push("double"));
        });
    });
    mouse_click(&mut scene, 1);
    scene.tick(140);
    assert!(hits.borrow().is_empty());
    mouse_click(&mut scene, 180);
    scene.tick(600);
    assert_eq!(hits.borrow().as_slice(), ["double"]);
    mouse_click(&mut scene, 700);
    scene.tick(1020);
    assert_eq!(hits.borrow().as_slice(), ["double", "single"]);
    mouse_click(&mut scene, 1100);
    scene.pointer_at(Pointer::Cancel, 1160);
    scene.tick(1500);
    mouse_click(&mut scene, 1600);
    present.set(false);
    scene.tick(1700);
    present.set(true);
    scene.tick(2100);
    assert_eq!(hits.borrow().as_slice(), ["double", "single"]);
    assert_eq!(std::iter::from_fn(|| scene.take_sound()).count(), 2);
}

/** 检查触屏在写值前决定由滑块还是嵌套滚动接管。 */
#[test]
fn touch_arbitrates_between_slider_and_nested_scroll_before_writing() {
    for horizontal in [false, true] {
        let offset = Signal::new(0.);
        let value = Signal::new(25.);
        let commits = Rc::new(RefCell::new(Vec::new()));
        let log = commits.clone();
        let mut scene = mount(|ui| {
            ui.scroll_view()
                .height(180.)
                .bind_offset(offset.clone())
                .content(|ui| {
                    ui.text("settings").height(45.);
                    ui.slider()
                        .test_tag("value")
                        .height(54.)
                        .bind_value(value.clone())
                        .on_commit(move |change| log.borrow_mut().push(change.source));
                    ui.text("end").height(600.);
                });
        });
        let area = scene.bounds_by_tag("value")[0];
        let x = area.x + area.width * 0.45;
        let y = area.y + area.height * 0.5;
        scene.touch_at(Pointer::Down { x, y }, 10);
        scene.touch_at(
            Pointer::Move {
                x: x + 1.,
                y: y - 2.,
            },
            15,
        );
        assert_eq!(value.peek(), 25.);
        let (x, y) = if horizontal {
            (x + 70., y - 4.)
        } else {
            (x + 4., y - 44.)
        };
        scene.touch_at(Pointer::Move { x, y }, 42);
        scene.touch_at(Pointer::Up { x, y }, 60);
        scene.tick(90);
        if horizontal {
            assert_eq!(offset.peek(), 0.);
            assert!(value.peek() > 50.);
            assert_eq!(commits.borrow().as_slice(), [InputSource::Touch]);
        } else {
            assert!(offset.peek() > 0.);
            assert_eq!(value.peek(), 25.);
            assert!(commits.borrow().is_empty());
            assert!(scene.take_sound().is_none());
        }
    }
}

/** 验证滑块响应鼠标按下并支持触屏轻点提交。 */
#[test]
fn slider_mouse_is_immediate_and_touch_tap_still_commits() {
    for touch in [false, true] {
        let value = Signal::new(0.);
        let mut scene = mount(|ui| {
            ui.scroll_view().height(110.).content(|ui| {
                ui.slider().height(52.).bind_value(value.clone());
                ui.text("more").height(310.);
            });
        });
        let down = Pointer::Down { x: 210., y: 26. };
        let up = Pointer::Up { x: 210., y: 26. };
        if touch {
            scene.touch_at(down, 10);
            assert_eq!(value.peek(), 0.);
            scene.touch_at(up, 70);
        } else {
            scene.pointer_at(down, 10);
            assert!(value.peek() > 50.);
            scene.pointer_at(up, 70);
        }
        assert!(value.peek() > 50.);
        assert!(scene.take_sound().is_some());
        assert!(scene.take_sound().is_none());
    }
}
