/*! 窗口负责模态、焦点与关闭。测试只通过应用可用的构建器驱动。 */
use minecraftui::*;
use std::{cell::RefCell, rc::Rc};

/** 按给定窗口高度布局对话框。 */
fn layout(scene: &mut Scene, height: f32) {
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 480.,
        height,
    });
}
/** 按无障碍标签查找交互目标。 */
fn target(scene: &Scene, label: &str) -> SemanticNode {
    scene
        .semantics()
        .into_iter()
        .find(|node| node.label == label)
        .unwrap_or_else(|| panic!("未找到 {label}，当前语义 {:?}", scene.semantics()))
}
/** 激活指定语义节点。 */
fn activate(scene: &mut Scene, name: &str) {
    let button = target(scene, name);
    assert!(scene.activate_semantic(&button.path));
    scene.tick(10);
}

/** 验证模态层脱离行布局且关闭被拒后可恢复触发器。 */
#[test]
fn modal_is_not_a_row_child_and_restores_the_trigger_after_a_veto() {
    let open = Signal::new(false);
    let allowed = Signal::new(false);
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut ui = Ui::new();
    ui.row().gap(8.).content(|ui| {
        let trigger = open.clone();
        ui.button("Open").on_activate(move |_| {
            trigger.set(true);
        });
        let checks = allowed.clone();
        let requests = events.clone();
        let closed = events.clone();
        ui.dialog()
            .width(310.)
            .bind_open(&open)
            .on_close_request(move |reason| {
                requests.borrow_mut().push(("ask", reason));
                checks.peek()
            })
            .on_closed(move |reason| {
                closed.borrow_mut().push(("closed", reason));
            })
            .show(|ui| {
                let name = ui.state("Local".to_owned());
                ui.column().gap(6.).content(|ui| {
                    ui.text_field().accessibility_label("Name").bind_text(name);
                    let dialog = ui.require::<MinecraftDialogActions>();
                    ui.button("Cancel").on_activate(move |_| {
                        dialog.try_close(MinecraftDialogCloseReason::Cancel);
                    });
                });
            });
        ui.button("Unrelated");
    });
    let mut scene = ui.mount();
    layout(&mut scene, 480.);
    let trigger = target(&scene, "Open");
    assert_eq!(trigger.bounds.width, 236.);
    activate(&mut scene, "Open");
    layout(&mut scene, 480.);
    assert!(
        scene
            .semantics()
            .iter()
            .all(|node| node.label != "Unrelated")
    );
    assert!(!scene.activate_semantic(&trigger.path));
    assert!(target(&scene, "Name").focused);
    assert!(scene.key(Key::Escape));
    layout(&mut scene, 480.);
    assert!(open.peek());
    allowed.set(true);
    activate(&mut scene, "Cancel");
    layout(&mut scene, 480.);
    assert!(!open.peek());
    assert!(target(&scene, "Open").focused);
    assert_eq!(
        &*events.borrow(),
        &[
            ("ask", MinecraftDialogCloseReason::Escape),
            ("ask", MinecraftDialogCloseReason::Cancel),
            ("closed", MinecraftDialogCloseReason::Cancel)
        ]
    );
}

/** 确认外部重新打开时丢弃旧草稿和关闭句柄。 */
#[test]
fn external_reopen_discards_draft_and_stale_close_handles() {
    let open = Signal::new(true);
    let previous = Rc::new(RefCell::new(Vec::<Rc<MinecraftDialogActions>>::new()));
    let endings = Signal::new(Vec::new());
    let mut ui = Ui::new();
    let log = endings.clone();
    let all = previous.clone();
    ui.dialog()
        .bind_open(&open)
        .on_closed(move |reason| {
            let mut items = log.peek();
            items.push(reason);
            log.set(items);
        })
        .show(move |ui| {
            let state = ui.state(0);
            let handle = ui.require::<MinecraftDialogActions>();
            let handles = all.clone();
            ui.on_mount(move || handles.borrow_mut().push(handle));
            ui.button(format!("Clicks {}", state.get()))
                .on_activate(move |_| {
                    state.set(state.peek() + 1);
                });
        });
    let mut scene = ui.mount();
    layout(&mut scene, 320.);
    activate(&mut scene, "Clicks 0");
    layout(&mut scene, 240.);
    target(&scene, "Clicks 1");
    open.set(false);
    open.set(true);
    layout(&mut scene, 240.);
    target(&scene, "Clicks 0");
    assert_eq!(endings.peek(), [MinecraftDialogCloseReason::External]);
    let handles = previous.borrow();
    assert_eq!(handles.len(), 2);
    assert!(!handles[0].try_close(MinecraftDialogCloseReason::Action));
    assert!(handles[1].is_open());
    assert!(open.peek());
    drop(handles);
    drop(scene);
    assert_eq!(
        endings.peek(),
        [
            MinecraftDialogCloseReason::External,
            MinecraftDialogCloseReason::Unmounted
        ]
    );
    assert!(!previous.borrow()[1].is_open());
}

/** 验证小窗口滚动及退出键只作用于顶层对话框。 */
#[test]
fn short_window_scroll_and_nested_escape_only_affect_the_top_layer() {
    let mut ui = Ui::new();
    let outer = Signal::new(true);
    let inner = Signal::new(false);
    let child = inner.clone();
    ui.dialog().bind_open(&outer).show(move |ui| {
        let toggle = child.clone();
        ui.button("Nested").on_activate(move |_| {
            toggle.set(true);
        });
        for index in 0..12 {
            ui.button(format!("Editor {index}")).height(40.);
        }
        ui.dialog().bind_open(&child).title("Nested").content(|ui| {
            ui.button("Inside");
        });
    });
    let mut scene = ui.mount();
    layout(&mut scene, 170.);
    assert!(
        scene
            .semantics()
            .iter()
            .any(|node| node.role == SemanticRole::ScrollView)
    );
    activate(&mut scene, "Nested");
    layout(&mut scene, 170.);
    target(&scene, "Inside");
    assert!(scene.key(Key::Escape));
    layout(&mut scene, 170.);
    assert!(!inner.peek() && outer.peek());
    assert!(target(&scene, "Nested").focused);
    for _ in 0..12 {
        scene.key(Key::Tab);
        scene.tick(32);
    }
    assert!(target(&scene, "Editor 11").focused);
    assert!(scene.key(Key::Escape));
    assert!(!outer.peek());
}

/** 验证确认守卫控制返回结果且只报告一次关闭。 */
#[test]
fn confirm_guard_controls_result_and_close_is_reported_once() {
    let mut ui = Ui::new();
    let allowed = Signal::new(false);
    let open = Signal::new(true);
    let result = Signal::new(0);
    let state = result.clone();
    let accept = allowed.clone();
    let reason = Signal::new(None);
    let closed = reason.clone();
    ui.confirm()
        .bind_open(&open)
        .confirm_text("Continue")
        .cancel_text("No")
        .on_close_request(move |_| accept.peek())
        .on_cancel(|| panic!("确认操作不应触发取消"))
        .on_closed(move |reason| {
            closed.set(Some(reason));
        })
        .on_confirm(move || {
            state.set(state.peek() + 1);
        });
    let mut scene = ui.mount();
    layout(&mut scene, 480.);
    activate(&mut scene, "Continue");
    assert!(open.peek());
    assert_eq!(result.peek(), 0);
    allowed.set(true);
    activate(&mut scene, "Continue");
    layout(&mut scene, 480.);
    assert_eq!(result.peek(), 1);
    assert_eq!(reason.peek(), Some(MinecraftDialogCloseReason::Confirm));
}

/** 同一份字段声明在页面和弹窗内使用不同状态。 */
fn name_field(ui: &mut Ui, name: &Signal<String>) {
    ui.text_field().accessibility_label("Name").bind_text(name);
}

/** 验证多记录草稿的校验、取消、旧回复丢弃和单次重试。 */
#[test]
fn record_drafts_validate_cancel_and_ignore_retired_replies_before_retrying_once() {
    /** 模拟异步保存操作的状态。 */
    #[derive(Clone, PartialEq)]
    enum Save {
        /** 允许用户继续编辑或开始保存。 */
        Idle,
        /** 已发出请求，拒绝重复提交。 */
        Pending,
        /** 保存失败并保留草稿。 */
        Failed,
        /** 已收到成功结果。 */
        Done(/** 成功保存的记录值。 */ String),
    }
    let inline = Signal::new("Inline".to_owned());
    let saved = Signal::new(["First".to_owned(), "Second".to_owned()]);
    let editing = Signal::new(0);
    let open = Signal::new(false);
    let jobs = Rc::new(RefCell::new(Vec::new()));
    let closes = Rc::new(RefCell::new(Vec::new()));
    let mut ui = Ui::new();
    name_field(&mut ui, &inline);
    let (record, visible, store, queue, events) = (
        editing.clone(),
        open.clone(),
        saved.clone(),
        jobs.clone(),
        closes.clone(),
    );
    ui.view(move |ui| {
        let id = record.get();
        let store = store.clone();
        let queue = queue.clone();
        let events = events.clone();
        ui.key(id, |ui| {
            ui.dialog()
                .bind_open(&visible)
                .on_closed(move |reason| events.borrow_mut().push((id, reason)))
                .show(move |ui| {
                    let draft = ui.remember(|| Signal::new(store.peek()[id].clone()));
                    name_field(ui, &draft);
                    let dialog = ui.require::<MinecraftDialogActions>();
                    let result = ui.state(Save::Idle);
                    let requests = ui.reply_to(&result);
                    let cancel = dialog.clone();
                    ui.button("Cancel").on_activate(move |_| {
                        cancel.try_close(MinecraftDialogCloseReason::Cancel);
                    });
                    let jobs = queue.clone();

                    let response = result.clone();
                    ui.button("Save")
                        .disabled(result.get() == Save::Pending || draft.get().trim().is_empty())
                        .on_activate(move |_| {
                            if let Some(reply) = requests.begin() {
                                response.set(Save::Pending);
                                jobs.borrow_mut().push((draft.peek(), reply));
                            }
                        });

                    match result.get() {
                        Save::Done(name) => {
                            let store = store.clone();
                            ui.on_mount(move || {
                                if dialog.try_close(MinecraftDialogCloseReason::Confirm) {
                                    let mut values = store.peek();
                                    values[id] = name;
                                    store.set(values);
                                }
                            });
                        }
                        Save::Failed => {
                            ui.text("Retry");
                        }
                        _ => {}
                    }
                });
        });
    });
    let mut scene = ui.mount();
    let frame = |scene: &mut Scene| {
        let bounds = Bounds {
            width: 300.,
            height: 250.,
            ..Bounds::default()
        };
        scene.layout(bounds);
        scene.tick(20);
        scene.layout(bounds);
    };
    let replace = |scene: &mut Scene, value: &str| {
        activate(scene, "Name");
        scene.edit_text(EditCommand::SelectAll);
        assert!(scene.input_text(value));
        frame(scene);
    };
    let check_name = |scene: &mut Scene, value: &str| {
        activate(scene, "Name");
        assert_eq!(scene.text_state().unwrap().text, value);
    };
    frame(&mut scene);
    check_name(&mut scene, "Inline");
    open.set(true);
    frame(&mut scene);
    replace(&mut scene, "   ");
    assert!(target(&scene, "Save").disabled);
    assert!(!scene.activate_semantic(&target(&scene, "Save").path));
    assert!(jobs.borrow().is_empty());
    replace(&mut scene, "Discard");
    activate(&mut scene, "Cancel");
    frame(&mut scene);
    check_name(&mut scene, "Inline");
    open.set(true);
    frame(&mut scene);
    check_name(&mut scene, "First");
    replace(&mut scene, "Wrong record");
    activate(&mut scene, "Save");
    let (name, retired) = jobs.borrow_mut().pop().unwrap();
    assert!(retired.send(Save::Done(name)));
    editing.set(1);
    frame(&mut scene);
    check_name(&mut scene, "Second");
    replace(&mut scene, "Modified");
    activate(&mut scene, "Save");
    let (_, failure) = jobs.borrow_mut().pop().unwrap();
    assert!(failure.send(Save::Failed));
    frame(&mut scene);
    assert!(open.peek());
    assert_eq!(saved.revision(), 0);
    check_name(&mut scene, "Modified");
    let path = target(&scene, "Save").path;
    assert!(scene.activate_semantic(&path));
    assert!(!scene.activate_semantic(&path));
    assert_eq!(jobs.borrow().len(), 1);
    let (name, success) = jobs.borrow_mut().pop().unwrap();
    assert!(success.send(Save::Done(name)));
    frame(&mut scene);
    assert!(!open.peek());
    assert_eq!(saved.peek(), ["First".to_owned(), "Modified".to_owned()]);
    assert_eq!(saved.revision(), 1);
    assert_eq!(inline.peek(), "Inline");
    assert_eq!(
        &*closes.borrow(),
        &[
            (0, MinecraftDialogCloseReason::Cancel),
            (0, MinecraftDialogCloseReason::Unmounted),
            (1, MinecraftDialogCloseReason::Confirm),
        ]
    );
}

/** 验证重入关闭守卫不会再次派发请求。 */
#[test]
fn reentrant_close_guard_does_not_dispatch_a_second_request() {
    let open = Signal::new(true);
    let handle = Rc::new(RefCell::new(None::<Rc<MinecraftDialogActions>>));
    let mut ui = Ui::new();
    let stored = handle.clone();
    ui.dialog()
        .bind_open(&open)
        .on_close_request(move |_| {
            assert!(
                !handle
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .try_close(MinecraftDialogCloseReason::Cancel)
            );
            true
        })
        .show(move |ui| {
            stored.replace(Some(ui.require::<MinecraftDialogActions>()));
            ui.button("Inside");
        });
    let mut scene = ui.mount();
    layout(&mut scene, 400.);
    assert!(scene.key(Key::Escape));
    assert!(!open.peek());
}

/** 声明在一行之中的临时浮层不得挤压相邻控件。模态切换时旧路径也不能绕过输入隔离。 */
#[test]
fn window_overlays_are_siblings_and_restore_focus_in_order() {
    let overlay = Signal::new(false);
    let drawer = Signal::new(false);
    let mask = Signal::new(false);
    let mut ui = Ui::new();
    ui.row().gap(8.).content(|ui| {
        ui.button("Open").on_activate({
            let overlay = overlay.clone();
            move |_| {
                overlay.set(true);
            }
        });
        ui.overlay()
            .bind_open(&overlay)
            .surface_size(220., 120.)
            .content({
                let drawer = drawer.clone();
                move |ui| {
                    let drawer = drawer.clone();
                    ui.button("Show drawer").on_activate(move |_| {
                        drawer.set(true);
                    });
                }
            });
        ui.drawer().bind_open(&drawer).drawer_size(200.).content({
            let mask = mask.clone();
            move |ui| {
                let mask = mask.clone();
                ui.button("Load").on_activate(move |_| {
                    mask.set(true);
                });
            }
        });
        let cancel = mask.clone();
        ui.loading_mask()
            .bind_open(&mask)
            .cancel_action("Cancel", move || {
                cancel.set(false);
            });
        ui.button("Background");
    });
    let mut scene = ui.mount();
    layout(&mut scene, 420.);
    let background = target(&scene, "Background");
    let original = target(&scene, "Open").bounds;
    assert_eq!(original.width, 236.);
    activate(&mut scene, "Open");
    assert!(!scene.activate_semantic(&background.path));
    let open_drawer = target(&scene, "Show drawer");
    assert_eq!(open_drawer.bounds.width, 220.);
    assert_eq!(open_drawer.bounds.x, 130.);
    activate(&mut scene, "Show drawer");
    assert!(!scene.activate_semantic(&open_drawer.path));
    let load = target(&scene, "Load");
    assert!(load.bounds.width <= 200.);
    activate(&mut scene, "Load");
    assert!(!scene.activate_semantic(&load.path));
    assert!(scene.key(Key::Escape));
    assert!(mask.peek());
    activate(&mut scene, "Cancel");
    assert!(!mask.peek());
    assert!(target(&scene, "Load").focused);
    assert!(scene.key(Key::Escape));
    scene.tick(32);
    assert!(!drawer.peek() && overlay.peek());
    assert!(target(&scene, "Show drawer").focused);
    assert!(scene.key(Key::Escape));
    scene.tick(48);
    let restored = target(&scene, "Open");
    assert!(restored.focused);
    assert_eq!(restored.bounds, original);
    assert_eq!(background.bounds, target(&scene, "Background").bounds);
}

/** 检查显式视口保留局部内容尺寸。 */
#[test]
fn explicit_viewport_preserves_the_local_base_extent() {
    let open = Signal::new(false);
    let mut ui = Ui::new();
    ui.overlay()
        .bind_open(&open)
        .viewport((480., 160.))
        .base(|ui| {
            ui.button("Local base");
        })
        .surface_size(168., 88.)
        .content(|ui| {
            ui.button("Local action");
        });
    ui.button("After");
    let mut scene = ui.mount();
    layout(&mut scene, 480.);
    assert_eq!(target(&scene, "After").bounds.y, 160.);
    open.set(true);
    scene.tick(16);
    let child = target(&scene, "Local action");
    assert_eq!(child.bounds.x, 156.);
    assert_eq!(child.bounds.y, 36.);
    open.set(false);
    scene.tick(32);
    assert_eq!(target(&scene, "After").bounds.y, 160.);
}

/** 验证无外部信号时菜单在重复声明后仍保持展开。 */
#[test]
fn menu_keeps_its_open_state_across_redeclarations_without_an_external_signal() {
    let title = Signal::new("Actions");
    let rename = title.clone();
    let mut ui = Ui::new();
    ui.view(move |ui| {
        ui.menu()
            .label(title.get())
            .items(vec![MinecraftMenuItem::new("Share")]);
    });
    let mut scene = ui.mount();
    layout(&mut scene, 380.);
    activate(&mut scene, "Actions");
    let option = target(&scene, "Share");
    rename.set("More");
    scene.tick(30);
    assert_eq!(target(&scene, "Share").path, option.path);
    assert!(scene.key(Key::Escape));
    scene.tick(50);
    assert!(scene.semantics().iter().all(|n| n.label != "Share"));
    assert!(!target(&scene, "More").disabled);
}
