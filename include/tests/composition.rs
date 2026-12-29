/*! 使用公开接口测试普通函数与原生容器，覆盖挂载和真实输入。 */
use minecraftui::*;
use std::{cell::RefCell, rc::Rc};

/** 按指定宽度布局并绘制组合场景。 */
fn render(scene: &mut Scene, width: f32) {
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width,
        height: 560.,
    });
}

/** 向场景发送一次完整的点击。 */
fn click(scene: &mut Scene, tag: &str) {
    let bounds = scene.bounds_by_tag(tag)[0];
    let (x, y) = (bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.);
    scene.pointer(Pointer::Down { x, y });
    scene.pointer(Pointer::Up { x, y });
    scene.tick(16);
}

/** 创建记录挂载和释放顺序的计数器视图。 */
fn counter(ui: &mut Ui, name: &str, generation: u8, log: &Rc<RefCell<Vec<String>>>) {
    let count = ui.state(0u32);
    let session = ui.remember_by(generation, || Signal::new(0u32));
    let value = format!("{name}/{}-{}", count.get(), session.get());
    let name_copy = name.to_owned();
    let log = log.clone();
    ui.effect(generation, move || {
        log.borrow_mut().push(format!("+{name_copy}:{generation}"));
        move || log.borrow_mut().push(format!("-{name_copy}:{generation}"))
    });
    ui.button(value).test_tag(name).on_activate(move |_| {
        count.set(count.peek() + 1);
        session.set(session.peek() + 1);
    });
}

/** 验证键跟随数据移动且只重启依赖发生变化的任务。 */
#[test]
fn keys_follow_data_and_only_removed_or_changed_dependencies_restart() {
    let mut ui = Ui::new();
    let order = Signal::new(vec!["a", "b"]);
    let generation = Signal::new(1);
    let log = Rc::new(RefCell::new(Vec::new()));
    let (ids, draft, events) = (order.clone(), generation.clone(), log.clone());
    ui.view(move |ui| {
        if ids.get().len() > 2 {
            ui.text("reordered");
        }
        ui.items_by_key(
            ids.get(),
            |name| *name,
            |ui, name| {
                counter(ui, name, if name == "a" { draft.get() } else { 1 }, &events);
            },
        );
    });
    let mut scene = ui.mount();
    render(&mut scene, 420.);
    let labels = |scene: &Scene| {
        scene
            .semantics()
            .into_iter()
            .filter(|node| node.role == SemanticRole::Button)
            .map(|node| node.label)
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(&scene), ["a/0-0", "b/0-0"]);
    click(&mut scene, "a");
    order.set(vec!["b", "c", "a"]);
    render(&mut scene, 420.);
    assert_eq!(labels(&scene), ["b/0-0", "c/0-0", "a/1-1"]);
    assert_eq!(&*log.borrow(), &["+a:1", "+b:1", "+c:1"]);
    generation.set(2);
    render(&mut scene, 420.);
    assert_eq!(labels(&scene)[2], "a/1-0");
    assert_eq!(&log.borrow()[3..], &["-a:1", "+a:2"]);
    order.set(vec!["b"]);
    render(&mut scene, 420.);
    assert_eq!(log.borrow().len(), 7);
    order.set(vec!["a", "b"]);
    render(&mut scene, 420.);
    assert_eq!(labels(&scene), ["a/0-0", "b/0-0"]);
    drop(scene);
    assert_eq!(log.borrow().len(), 10);
}

/** 检查重复键错误指出实际冲突的数据组。 */
#[test]
#[should_panic(expected = "重复声明键")]
fn duplicate_data_keys_explain_the_actual_group() {
    Ui::new().items_by_key(
        [1, 1],
        |item| *item,
        |ui, _| {
            ui.slider();
        },
    );
}

/** 确认嵌套视图与类型化配置不会增加布局节点。 */
#[test]
fn nested_views_and_typed_overrides_do_not_insert_layout_nodes() {
    /** 验证祖先配置就近覆盖的示例主题。 */
    struct Theme(/** 当前作用域的主题名称。 */ &'static str);
    /** 用来检查不同类型的上下文是否相互独立。 */
    struct Marker(/** 用于区分作用域的测试编号。 */ u8);
    let mut ui = Ui::new();
    ui.provide(Theme("outer"), |ui| {
        ui.row().gap(8.).content(|ui| {
            ui.provide(Theme("inside"), |ui| {
                ui.provide(Marker(9), |ui| {
                    ui.view(|ui| {
                        assert_eq!(ui.require::<Marker>().0, 9);
                        let theme = ui.require::<Theme>();
                        ui.button(theme.0).test_tag("first");
                    });
                });
            });
            let theme = ui.require::<Theme>();
            ui.button(theme.0).test_tag("last");
        });
    });
    assert!(ui.inherited::<Theme>().is_none());
    let mut scene = ui.mount();
    render(&mut scene, 408.);
    assert_eq!(scene.bounds_by_tag("first")[0].width, 200.);
    assert_eq!(scene.bounds_by_tag("last")[0].x, 208.);
    assert!(scene.semantics().iter().any(|node| node.label == "inside"));
    assert!(scene.semantics().iter().any(|node| node.label == "outer"));
}

/** 验证行、按钮和拖动竞争只产生一次目标反馈。 */
#[test]
fn row_child_button_and_drag_select_one_target_and_one_feedback() {
    let mut ui = Ui::new();
    let hits = Rc::new(RefCell::new(Vec::new()));
    let (parent, child) = (hits.clone(), hits.clone());
    let level = Signal::new(0.0);
    let disabled = Signal::new(false);
    let locked = disabled.clone();
    ui.row()
        .align(CrossAxisAlignment::Center)
        .disabled(Binding::derive(move || locked.get()))
        .accessibility_label("Collection")
        .on_activate(move |source| parent.borrow_mut().push(("row", source)))
        .content(|ui| {
            ui.text("Body").test_tag("body");
            ui.button("Details")
                .variant(MinecraftButtonVariant::Primary)
                .width(110.)
                .test_tag("button")
                .on_activate(move |source| {
                    child.borrow_mut().push(("button", source));
                });
            ui.slider()
                .width(180.)
                .bind_value(level.clone())
                .test_tag("slider");
        });
    let mut scene = ui.mount();
    render(&mut scene, 540.);
    click(&mut scene, "body");
    assert_eq!(scene.take_sound(), Some(Sound::Click));
    assert_eq!(scene.take_sound(), None);
    click(&mut scene, "button");
    assert_eq!(scene.take_sound(), Some(Sound::Button));
    assert_eq!(scene.take_sound(), None);
    let bounds = scene.bounds_by_tag("slider")[0];
    let y = bounds.y + bounds.height * 0.5;
    scene.pointer(Pointer::Down {
        x: bounds.x + 30.,
        y,
    });
    scene.pointer(Pointer::Move {
        x: bounds.x + 145.,
        y,
    });
    scene.pointer(Pointer::Up {
        x: bounds.x + 145.,
        y,
    });
    assert!(level.get() > 50.);
    assert_eq!(
        &*hits.borrow(),
        &[("row", InputSource::Mouse), ("button", InputSource::Mouse)]
    );
    disabled.set(true);
    render(&mut scene, 540.);
    click(&mut scene, "button");
    click(&mut scene, "body");
    assert_eq!(hits.borrow().len(), 2);
}

/** 检查堆叠子项优先，更新父回调时保留后代状态。 */
#[test]
fn stacked_child_wins_and_parent_callback_is_replaced_without_resetting_descendants() {
    let mut ui = Ui::new();
    let state = Signal::new(0);
    let epoch = Signal::new(1);
    let output = state.clone();
    let version = epoch.clone();
    ui.view(move |ui| {
        let current = version.get();
        let result = output.clone();
        ui.stack()
            .height(72.)
            .on_activate(move |_| {
                result.set(current);
            })
            .content(|ui| {
                ui.text("Surface").height(72.);
                ui.switch()
                    .width(92.)
                    .test_tag("toggle")
                    .default_checked(false);
            });
    });
    let mut scene = ui.mount();
    render(&mut scene, 420.);
    click(&mut scene, "toggle");
    assert_eq!(state.get(), 0);
    epoch.set(2);
    render(&mut scene, 420.);
    let checked = scene
        .semantics()
        .into_iter()
        .find(|node| node.role == SemanticRole::Switch)
        .unwrap();
    assert_eq!(checked.checked, Some(true));
    scene.pointer(Pointer::Down { x: 300., y: 20. });
    scene.pointer(Pointer::Up { x: 300., y: 20. });
    assert_eq!(state.get(), 2);
}

/** 验证延迟挂载和卸载时只释放一次。 */
#[test]
fn mount_is_deferred_and_unmount_releases_once() {
    let mut ui = Ui::new();
    let hits = Signal::new(0);
    let (start, finish) = (hits.clone(), hits.clone());
    ui.on_mount(move || {
        start.set(start.peek() + 1);
    });
    ui.on_unmount(move || {
        finish.set(finish.peek() + 10);
    });
    ui.text("mounted");
    assert_eq!(hits.peek(), 0);
    let mut scene = ui.mount();
    render(&mut scene, 420.);
    assert_eq!(hits.peek(), 1);
    drop(scene);
    assert_eq!(hits.peek(), 11);
}

/** 借用和按值绑定访问同一信号，获取句柄本身不应订阅当前值。 */
#[test]
fn borrowed_bindings_share_state_without_subscribing_the_declaration() {
    let mut ui = Ui::new();
    let checked = Signal::new(false);
    let calls = Rc::new(std::cell::Cell::new(0));
    let source = checked.clone();
    let declarations = calls.clone();
    ui.view(move |ui| {
        declarations.set(declarations.get() + 1);
        ui.switch().test_tag("borrowed").bind_checked(&source);
        ui.checkbox().test_tag("owned").bind_checked(source.clone());
        let level = ui.state(30.0);
        ui.slider().bind_value(&level);
        ui.number_input().bind_value(&level);
        let selection = ui.state(String::new());
        ui.list().bind_selection(&selection);
    });
    let mut scene = ui.mount();
    render(&mut scene, 360.);
    let initial = calls.get();
    click(&mut scene, "borrowed");
    render(&mut scene, 360.);
    assert!(checked.peek());
    click(&mut scene, "owned");
    render(&mut scene, 360.);
    assert!(!checked.peek());
    assert_eq!(calls.get(), initial);
}

/** 切换投影分支并验证临时订阅得到释放。 */
#[test]
fn distinct_projections_switch_branches_and_release_temporary_subscriptions() {
    use std::cell::Cell;
    let items = Signal::new(vec![0i32, 2, 4]);
    let selected = Signal::new(0usize);
    let index = selected.clone();
    let projection = items.select(move |rows| rows[index.get()] / 2);
    let calls = Rc::new(Cell::new(0));
    let wakes = calls.clone();
    let observer = FrameObserver::default();
    observer.set_waker(Some(Rc::new(move || wakes.set(wakes.get() + 1))));
    assert_eq!(observer.track(|| projection.get()), 0);
    items.set(vec![1, 3, 4]);
    assert_eq!(calls.get(), 0);
    selected.set(1);
    assert_eq!(calls.get(), 1);
    assert_eq!(observer.track(|| projection.get()), 1);
    items.set(vec![9, 2, 5]);
    assert_eq!(calls.get(), 1);
    let choose = Signal::new(true);
    let left = Signal::new(7);
    let right = Signal::new(7);
    let flag = choose.clone();
    let (a, b) = (left.clone(), right.clone());
    let temporary = Rc::new(());
    let weak = Rc::downgrade(&temporary);
    observer.track(|| {
        Binding::distinct(move || {
            let _ = &temporary;
            if flag.get() { a.get() } else { b.get() }
        })
        .get()
    });
    choose.set(false);
    left.set(8);
    assert_eq!(calls.get(), 1);
    right.set(9);
    assert_eq!(calls.get(), 2);
    observer.track(|| {});
    assert!(weak.upgrade().is_none());
}

/** 验证可比较视图保留固定兄弟节点并重新绑定变化的输入。 */
#[test]
fn comparable_views_preserve_fixed_siblings_and_rebind_changed_inputs() {
    /** 构建用于比较输入变化的测试行。 */
    fn row(ui: &mut Ui, input: &(usize, bool)) {
        ui.switch().checked(input.1).test_tag(input.0.to_string());
    }
    let values = Signal::new(vec![false; 100]);
    let source = values.clone();
    let mut ui = Ui::new();
    ui.view(move |ui| {
        for (index, checked) in source.get().into_iter().enumerate() {
            ui.key(index, |ui| {
                ui.view_with((index, checked), row);
            });
        }
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 340.,
        height: 10_000.,
        ..Default::default()
    });
    scene.tick(0);
    let before = scene.layout_stats();
    let mut next = values.peek();
    next[43] = true;
    values.set(next);
    scene.tick(1);
    let after = scene.layout_stats();
    assert!(
        after.measurements - before.measurements <= 6,
        "{before:?} -> {after:?}"
    );
    assert!(after.reused_measurements - before.reused_measurements >= 99);
    assert!(
        scene
            .semantics()
            .iter()
            .any(|node| node.test_tag.as_deref() == Some("43") && node.checked == Some(true))
    );
    let before = scene.layout_stats();
    render(&mut scene, 258.);
    assert!(scene.layout_stats().measurements - before.measurements >= 100);
}
