/*! 通过公开 API 验证滚动位置、可见窗口、按需测量与手势。 */
use minecraftui::{Pointer, prelude::*};
use std::{cell::Cell, rc::Rc};

/** 在固定视口中挂载惰性列表。 */
fn mount(content: impl FnOnce(&mut Ui)) -> Scene {
    let mut ui = Ui::new();
    content(&mut ui);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 320.,
        height: 480.,
    });
    frame(&mut scene);
    scene
}

/** 推进列表布局和绘制一帧。 */
fn frame(scene: &mut Scene) {
    for time in 1..=3 {
        scene.tick(time * 16);
    }
}

/** 验证头部插入后保留首个可见键，删除后回退到原索引。 */
#[test]
fn prepend_keeps_first_visible_key_and_deletion_falls_back_to_its_index() {
    let order = Signal::new(Rc::new((0..500).collect::<Vec<i32>>()));
    let (length, keys, values) = (order.clone(), order.clone(), order.clone());
    let controller = ScrollController::new();
    controller.scroll_to(4000.);
    let mut scene = mount(|ui| {
        ui.lazy_column(
            Binding::derive(move || length.get().len()),
            move |ui, index| {
                let id = values.get()[index].to_string();
                ui.text(id.clone()).height(40.).test_tag(id);
            },
        )
        .item_key(move |index| keys.get()[index].to_string())
        .item_size(40.)
        .height(120.)
        .controller(&controller);
    });
    assert_eq!(controller.anchor().key.as_deref(), Some("100"));
    let before = scene.bounds_by_tag("100")[0];
    order.set(Rc::new((-3..500).collect()));
    frame(&mut scene);
    assert_eq!(controller.offset(), 4120.);
    assert_eq!(scene.bounds_by_tag("100"), vec![before]);
    let anchor = controller.anchor();
    order.set(Rc::new((-3..500).filter(|v| *v != 100).collect()));
    frame(&mut scene);
    assert_eq!(controller.anchor().key.as_deref(), Some("101"));
    controller.restore(anchor);
    frame(&mut scene);
    assert_eq!(controller.anchor().index, 103);
    assert_eq!(scene.bounds_by_tag("101"), vec![before]);
    order.set(Rc::new(vec![]));
    frame(&mut scene);
    assert_eq!(controller.offset(), 0.);
    assert_eq!(controller.anchor().key, None);
}

/** 核对滚动只挂载新进入的行，观察值变化只更新对应部分。 */
#[test]
fn scrolling_only_mounts_entering_rows_and_observed_updates_are_local() {
    let controller = ScrollController::new();
    let runs = Rc::new(Cell::new(0));
    let observed = runs.clone();
    let value = Signal::new(0);
    let input = value.clone();
    let mut scene = mount(|ui| {
        ui.lazy_column(100_000usize, move |ui, index| {
            observed.set(observed.get() + 1);
            let v = if index == 2 { input.get() } else { 0 };
            ui.text(format!("#{index} {v}")).height(40.).test_tag("row");
        })
        .overscan(1)
        .item_size(40.)
        .controller(&controller)
        .height(160.);
    });
    assert_eq!(scene.bounds_by_tag("row").len(), 5);
    let start = runs.get();
    controller.scroll_to(1.);
    frame(&mut scene);
    assert_eq!(runs.get() - start, 1);
    controller.scroll_to(3.);
    frame(&mut scene);
    assert_eq!(runs.get() - start, 1);
    value.set(1);
    frame(&mut scene);
    assert_eq!(runs.get() - start, 2);
    controller.scroll_to_index(90_000);
    frame(&mut scene);
    assert_eq!(controller.anchor().index, 90_000);
    assert!(scene.bounds_by_tag("row").len() <= 6);
    let end = runs.get();
    value.set(2);
    frame(&mut scene);
    assert_eq!(end, runs.get());
}

/** 检查混合行高同时使用实测尺寸和显式尺寸。 */
#[test]
fn mixed_heights_use_measured_sizes_and_explicit_sizes() {
    let fixed = ScrollController::new();
    let measured = ScrollController::new();
    /** 给测试行指定可区分的尺寸。 */
    fn size(i: usize) -> f32 {
        if i.is_multiple_of(2) { 24. } else { 68. }
    }
    let mut scene = mount(|ui| {
        ui.lazy_column(100usize, |ui, i| {
            ui.text(i.to_string())
                .height(size(i))
                .test_tag(format!("f{i}"));
        })
        .item_size_by(size)
        .controller(&fixed)
        .height(160.);
        ui.lazy_column(100usize, |ui, i| {
            ui.text(i.to_string())
                .height(size(i))
                .test_tag(format!("m{i}"));
        })
        .estimated_item_size(40.)
        .controller(&measured)
        .height(160.);
    });
    for controller in [&fixed, &measured] {
        controller.scroll_to_index(3);
    }
    frame(&mut scene);
    assert_eq!(fixed.offset(), 116.);
    assert_eq!(measured.offset(), 116.);
    assert_eq!(scene.bounds_by_tag("f3")[0].y, 0.);
    assert_eq!(scene.bounds_by_tag("m3")[0].y, 160.);
}

/** 验证按钮上的横向拖动只滚动列表。 */
#[test]
fn horizontal_drag_on_button_scrolls_without_activation() {
    let controller = ScrollController::new();
    let mut scene = mount(|ui| {
        ui.lazy_row(100usize, |ui, i| {
            ui.button(i.to_string())
                .height(48.)
                .test_tag(i.to_string())
                .on_activate(|_| panic!("拖动不应点击"));
        })
        .item_size(80.)
        .controller(&controller)
        .height(48.);
    });
    assert_eq!(scene.bounds_by_tag("1")[0].x, 80.);
    scene.touch_at(Pointer::Down { x: 225., y: 23. }, 100);
    scene.touch_at(Pointer::Move { x: 190., y: 23. }, 120);
    scene.touch_at(Pointer::Move { x: 125., y: 23. }, 140);
    scene.touch_at(Pointer::Up { x: 125., y: 23. }, 180);
    scene.tick(200);
    assert!(
        controller.offset() > 60.,
        "offset {:?}",
        controller.offset()
    );
    assert_eq!(scene.bounds_by_tag("2")[0].x, 160. - controller.offset());
    assert!(scene.take_sound().is_none());
}

/** 检查列表屏外行与屏内行共享选择模型。 */
#[test]
fn ore_list_shares_the_selection_model_for_offscreen_rows() {
    use minecraftui::{MinecraftListItem, MinecraftListMode};
    let controller = ScrollController::new();
    let selected = Signal::new(None::<String>);
    let mut scene = mount(|ui| {
        let rows = (0..500)
            .map(|i| MinecraftListItem::new(format!("id-{i}"), format!("Row {i}")))
            .collect();
        ui.list()
            .items(rows)
            .mode(MinecraftListMode::Single)
            .bind_selection(selected.clone())
            .height(200.)
            .virtualized(&controller);
    });
    assert!(scene.semantics().iter().all(|n| n.label != "Row 300"));
    controller.scroll_to_key("id-300");
    frame(&mut scene);
    let entries = scene.semantics();
    assert!(entries.len() < 40);
    let target = entries
        .iter()
        .find(|n| n.label == "Row 300")
        .expect("按业务键定位后挂载目标行");
    assert!(scene.activate_semantic(&target.path));
    assert_eq!(selected.get().as_deref(), Some("id-300"));
    controller.scroll_to_index(0);
    frame(&mut scene);
    assert!(scene.semantics().iter().all(|n| n.label != "Row 300"));
    assert_eq!(selected.get().as_deref(), Some("id-300"));
}

/** 检查横向滚动目标在视口变化后保持至用户主动滚动。 */
#[test]
fn horizontal_destination_survives_viewport_resize_until_user_scroll() {
    let controller = ScrollController::new();
    let mut scene = mount(|ui| {
        ui.lazy_row(10usize, |ui, i| {
            ui.text(i.to_string()).test_tag(i.to_string());
        })
        .controller(&controller)
        .item_size(40.)
        .height(40.);
    });
    controller.scroll_to_index(6);
    frame(&mut scene);
    assert_eq!(controller.offset(), 80.);
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 120.,
        height: 440.,
    });
    frame(&mut scene);
    assert_eq!(controller.offset(), 240.);
    assert_eq!(scene.bounds_by_tag("6")[0].x, 0.);
    controller.scroll_to_index(9);
    frame(&mut scene);
    controller.offset_signal().set(64.);
    frame(&mut scene);
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 100.,
        height: 440.,
    });
    frame(&mut scene);
    assert_eq!(controller.offset(), 64.);
}

/** 验证工作量计数按窗口隔离并反映实际布局。 */
#[test]
fn work_counters_follow_real_layout_and_are_window_local() {
    let value = Signal::new("One".to_owned());
    let text = value.clone();
    let mut first = mount(move |ui| {
        ui.view(move |ui| {
            ui.text(text.get());
        });
    });
    let second = mount(|ui| {
        ui.text("Two");
    });
    let isolated = second.layout_stats();
    let before = first.layout_stats();
    assert!(before.declarations > 0 && before.measurements > 0);
    first.tick(80);
    assert_eq!(before, first.layout_stats());
    value.set("A longer title".to_owned());
    first.tick(96);
    let changed = first.layout_stats();
    assert!(changed.declarations > before.declarations);
    assert!(changed.measurements > before.measurements);
    first.invalidate_layout();
    first.tick(112);
    assert!(first.layout_stats().measurements > changed.measurements);
    assert_eq!(first.layout_stats().declarations, changed.declarations);
    assert_eq!(isolated, second.layout_stats());
}
