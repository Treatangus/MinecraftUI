/*! 两次独立挂载之间只传递字符串，确保恢复键不依赖声明位置或旧控件实例。 */
use minecraftui::prelude::*;
use std::{cell::RefCell, rc::Rc};

/** 快照测试使用的固定窗口边界。 */
fn bounds() -> Bounds {
    Bounds {
        x: 0.,
        y: 0.,
        width: 320.,
        height: 440.,
    }
}

/** 检查重启后只恢复显式键并隔离不同记录。 */
#[test]
fn restart_uses_explicit_keys_only_and_keeps_records_separate() {
    let mut app = Application::new(|ui| {
        let draft = ui.saveable("profile/1/name", String::new());
        let ordinary = ui.state(0);
        draft.set("Steve".into());
        ordinary.set(1234567);
        ui.saveable("other", 42u16);
        ui.saveable("large", "x".repeat(4097));
        ui.saveable("overflow", f32::NAN);
        ui.text(draft.get());
    });
    app.layout(bounds());
    app.tick(0);
    app.suspend();
    app.resume();
    let serialized = app.snapshot().as_json().to_owned();
    drop(app);
    assert!(serialized.contains("Steve"));
    assert!(
        !serialized.contains("1234567")
            && !serialized.contains("large")
            && !serialized.contains("overflow")
    );
    let snapshot = UiSnapshot::from_json(&serialized).unwrap();
    let mut next = Application::restore(&snapshot, |ui| {
        assert_eq!(
            ui.saveable("profile/2/name", String::from("Alex")).get(),
            "Alex"
        );
        assert_eq!(ui.saveable("other", 7i32).get(), 7);
        assert_eq!(ui.saveable("profile/1/name", String::new()).get(), "Steve");
        ui.text("restored").test_tag("restored");
    });
    next.layout(bounds());
    next.tick(0);
    assert_eq!(next.scene().bounds_by_tag("restored").len(), 1);
}

/** 验证忽略无效快照且可逐条恢复有效数据。 */
#[test]
fn invalid_snapshots_are_ignored_and_invalid_entries_recover_individually() {
    for text in ["", r#"{"version":2,"values":[]}"#, "???", "[]"] {
        assert!(UiSnapshot::from_json(text).is_none());
    }
    let snapshot = UiSnapshot::from_json(
        r#"{"version":1,"values":[["a",["u8",999]],["b",["bool",true]],["bad"],[42,0]]}"#,
    )
    .unwrap();
    let state = UiState::restore(&snapshot);
    assert_eq!(state.signal("a", 7u8).get(), 7);
    assert!(state.signal("b", false).get());
    for index in 0..1000 {
        state.signal(index.to_string(), index);
    }
    let data = state.snapshot();
    assert!(data.as_json().len() <= 128 * 1024);
    assert_eq!(state.signal("0", -1).get(), -1);
    assert_eq!(state.signal("999", -1).get(), 999);
}

/** 核对列表插入和业务键缺失时的滚动锚点恢复。 */
#[test]
fn saved_scroll_anchor_survives_insertion_and_missing_business_key() {
    let mut ui = Ui::new();
    let controller = ui.saveable_scroll("people");
    controller.scroll_to(4032.);
    ui.lazy_column(1000usize, |ui, i| {
        ui.text(i.to_string());
    })
    .height(160.)
    .item_size(40.)
    .item_key(|i| i.to_string())
    .controller(&controller);
    let mut app = Application::from_ui(ui);
    app.layout(bounds());
    app.tick(1);
    let snapshot = app.snapshot();
    drop(app);
    let mut next = Ui::with_snapshot(&snapshot);
    let shift = next.saveable_scroll("people");
    next.lazy_column(1003usize, |ui, i| {
        ui.text(i.to_string());
    })
    .height(160.)
    .item_size(40.)
    .item_key(|i| (i as i32 - 3).to_string())
    .controller(&shift);
    let mut scene = next.mount();
    scene.layout(bounds());
    scene.tick(1);
    assert_eq!(shift.offset(), 4152.);
    let mut missing = Ui::with_snapshot(&snapshot);
    let deleted = missing.saveable_scroll("people");
    missing
        .lazy_column(1000usize, |ui, i| {
            ui.text(i.to_string());
        })
        .height(160.)
        .item_size(40.)
        .item_key(|i| format!("new-{i}"))
        .controller(&deleted);
    let mut scene = missing.mount();
    scene.layout(bounds());
    scene.tick(1);
    assert_eq!(deleted.offset(), 4032.);
    assert_eq!(deleted.anchor().key.as_deref(), Some("new-100"));
}

/** 检查屏外值按需保存、限制数量并按行隔离。 */
#[test]
fn offscreen_values_are_opt_in_bounded_and_isolated_per_row() {
    for capacity in [0, 1] {
        let history = Rc::new(RefCell::new(vec![]));
        let seen = history.clone();
        let controller = ScrollController::new();
        let mut ui = Ui::new();
        ui.lazy_column(20usize, move |ui, i| {
            let value = ui.saveable("expanded", false);
            let local = ui.state(false);
            seen.borrow_mut().push((i, value.peek(), local.peek()));
            value.set(true);
            local.set(true);
            ui.text(i.to_string());
        })
        .height(40.)
        .item_size(40.)
        .overscan(0)
        .item_key(|i| format!("id-{i}"))
        .retain_state(capacity)
        .controller(&controller);
        let mut scene = ui.mount();
        scene.layout(bounds());
        scene.tick(0);
        for (step, i) in [1, 0, 2, 3, 0].into_iter().enumerate() {
            controller.scroll_to_index(i);
            scene.tick((step as u64 + 1) * 16);
        }
        let visits = history.borrow();
        assert_eq!(
            &*visits,
            &[
                (0, false, false),
                (1, false, false),
                (0, capacity > 0, false),
                (2, false, false),
                (3, false, false),
                (0, false, false)
            ]
        );
    }
}

/** 同一份 1.1 快照可重复恢复，窗口之间不共享活动信号。 */
#[test]
fn original_snapshot_is_preserved_and_can_restore_independent_windows() {
    let raw = r#"{ "version": 1, "values": [["volume", ["u8", 30]]] }"#;
    let snapshot = UiSnapshot::from_json(raw).unwrap();
    let first = UiState::restore(&snapshot);
    first.signal("volume", 0u8).set(70);
    let second = UiState::restore(&snapshot);
    assert_eq!(second.signal("volume", 0u8).get(), 30);
    assert_eq!(snapshot.as_json(), raw);
    assert!(UiSnapshot::from_json(&" ".repeat(128 * 1024 + 1)).is_none());
    let entries = vec!["null"; 257].join(",");
    let json = format!(r#"{{"version":1,"values":[{entries}]}}"#);
    assert!(UiSnapshot::from_json(&json).is_none());
    let history = format!(r#"[1,["home",{json}]]"#);
    assert!(Navigator::restore(&history, |route| Some(route.to_owned())).is_none());
}
