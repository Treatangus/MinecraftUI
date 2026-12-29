/*! 窗口隔离与异步结果投递。 */
use minecraftui::prelude::*;
use minecraftui::{Key, MinecraftFilePicker, MinecraftFilePickerResult, Pointer, Sound};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/** 异步应用用例的固定窗口边界。 */
fn window() -> Bounds {
    Bounds {
        x: 0.,
        y: 0.,
        width: 480.,
        height: 320.,
    }
}

/** 验证重新绑定、卸载及关闭后均丢弃旧回复。 */
#[test]
fn pending_replies_do_not_survive_rebind_unmount_or_close() {
    let first = Signal::new(0);
    let second = Signal::new(0);
    let show = Signal::new(true);
    let selection = Signal::new(false);
    let latest = Rc::new(RefCell::new(None));
    let (a, b, visible, use_second, store) = (
        first.clone(),
        second.clone(),
        show.clone(),
        selection.clone(),
        latest.clone(),
    );
    let mut app = Application::new(move |ui| {
        if visible.get() {
            let target = if use_second.get() { &b } else { &a };
            store.replace(Some(ui.reply_to(target)));
            ui.text(target.get().to_string());
        }
    });
    app.layout(window());
    let wakes = Arc::new(AtomicUsize::default());
    let count = wakes.clone();
    app.set_dispatch_waker(Some(Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    })));
    let begin = || latest.borrow().as_ref().unwrap().begin().unwrap();
    let old = begin();
    let next = begin();
    assert!(!old.send(1));
    assert!(std::thread::spawn(move || next.send(2)).join().unwrap());
    assert_eq!(first.get(), 0);
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    app.tick(1);
    assert_eq!(first.get(), 2);
    assert!(begin().send(3));
    selection.set(true);
    app.tick(2);
    assert_eq!(first.get(), 2);
    assert_eq!(second.get(), 0);
    assert!(begin().send(4));
    show.set(false);
    app.tick(3);
    assert_eq!(second.get(), 0);
    assert!(latest.borrow().as_ref().unwrap().begin().is_none());
    show.set(true);
    app.tick(4);
    let retired = begin();
    drop(app);
    assert!(!retired.send(5));
}

/** 验证独立请求按序交付且可合并唤醒。 */
#[test]
fn independent_results_arrive_in_order_and_wakes_are_coalesced() {
    let mut ui = Ui::new();
    let target = Signal::new(0);
    let history = Rc::new(RefCell::new(Vec::new()));
    let state = target.clone();
    let log = history.clone();
    let _watch = target.watch(move || log.borrow_mut().push(state.peek()));
    let requests = ui.reply_to(&target);
    let first = requests.begin_independent().unwrap();
    let second = requests.begin_independent().unwrap();
    let mut app = Application::from_ui(ui);
    let wakes = Arc::new(AtomicUsize::default());
    let count = wakes.clone();
    app.set_dispatch_waker(Some(Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    })));
    app.suspend();
    assert!(second.send(200));
    assert!(first.send(100));
    assert_eq!(1, wakes.load(Ordering::Relaxed));
    app.resize(720., 360.);
    app.scene_mut().set_safe_area(Insets::new(12., 0., 0., 0.));
    app.scene_mut().set_ui_scale(1.25);
    app.tick(1);
    assert!(history.borrow().is_empty());
    app.resume();
    app.tick(2);
    assert_eq!(&*history.borrow(), &[200, 100]);
    let abandoned = requests.begin().unwrap();
    requests.cancel();
    assert!(!abandoned.send(3));
    drop(app);
    assert!(requests.begin().is_none());
}

/** 验证记忆值只在所选分支发生变化时重新计算。 */
#[test]
fn memo_recomputes_only_after_the_selected_branch_changes() {
    let left = Signal::new(1);
    let right = Signal::new(2);
    let choice = Signal::new(false);
    let evaluations = Rc::new(std::cell::Cell::new(0));
    let (a, b, which, count) = (
        left.clone(),
        right.clone(),
        choice.clone(),
        evaluations.clone(),
    );
    let result = Memo::new(move || {
        count.set(count.get() + 1);
        if which.get() { b.get() } else { a.get() }
    });
    assert_eq!(result.get(), 1);
    right.set(4);
    assert_eq!(result.get(), 1);
    assert_eq!(evaluations.get(), 1);
    choice.set(true);
    assert_eq!(result.binding().get(), 4);
    left.set(5);
    assert_eq!(result.get(), 4);
    assert_eq!(evaluations.get(), 2);
}

/** 两个窗口的文件选择服务彼此独立。重声明后仍复用同一通道，自定义宿主保持显式选择权。 */
#[test]
fn file_input_uses_nearest_picker_and_keeps_one_channel_per_window() {
    let channel = MinecraftFilePicker::default();
    let custom = channel.clone();
    let mut app = Application::new(move |ui| {
        ui.file_input().accept(".png");
        ui.provide(custom.clone(), |ui| {
            ui.file_input().accept(".zip");
        });
    });
    let second = Application::new(|ui| {
        ui.file_input();
    });
    app.layout(window());
    let first = app.file_picker().unwrap();
    let other = second.file_picker().unwrap();
    let actions = app
        .scene()
        .semantics()
        .into_iter()
        .filter(|node| node.path.last().is_some_and(|s| s == "browse"))
        .collect::<Vec<_>>();
    assert_eq!(actions.len(), 2);
    assert!(app.activate_semantic(&actions[0].path));
    let request = first.take_request().expect("窗口选择器收到第一个请求");
    assert_eq!(request.accept, ".png");
    assert!(other.take_request().is_none());
    assert!(channel.take_request().is_none());
    app.resize(320., 600.);
    assert!(Rc::ptr_eq(&first, &app.file_picker().unwrap()));
    assert!(app.activate_semantic(&actions[1].path));
    let nested = channel.take_request().expect("局部选择器收到第二个请求");
    assert_eq!(nested.accept, ".zip");
    assert!(channel.complete(nested.id, MinecraftFilePickerResult::Cancelled));
    assert!(!first.complete(request.id + 1, MinecraftFilePickerResult::Failed));
    assert!(first.complete(request.id, MinecraftFilePickerResult::Cancelled));
    assert!(!first.complete(request.id, MinecraftFilePickerResult::Failed));
}

/** 宿主只需提交原始安全边距。多次缩放后不累积误差，暂停时沿用最后的完整几何。 */
#[test]
fn safe_area_and_viewport_follow_ui_scale_and_resume_together() {
    let seen = Rc::new(RefCell::new(None));
    let observed = seen.clone();
    let mut app = Application::new(move |ui| {
        let view = ui.viewport();
        observed.replace(Some((view.width, view.height, ui.safe_area())));
        ui.text("title");
    });
    app.resize(400., 900.);
    let area = Insets::new(8., 24., 4., 36.);
    app.scene_mut().set_safe_area(area);
    assert_eq!(*seen.borrow(), Some((400., 900., area)));
    app.scene_mut().set_ui_scale(2.);
    assert_eq!(
        *seen.borrow(),
        Some((200., 450., Insets::new(4., 12., 2., 18.)))
    );
    app.suspend();
    app.scene_mut().set_ui_scale(1.);
    app.resize(900., 400.);
    app.scene_mut()
        .set_safe_area(Insets::new(24., 0., f32::NAN, -1.));
    assert_eq!(
        *seen.borrow(),
        Some((200., 450., Insets::new(4., 12., 2., 18.)))
    );
    app.resume();
    assert_eq!(
        *seen.borrow(),
        Some((900., 400., Insets::new(24., 0., 0., 0.)))
    );
}

/** 窗口挂起不允许任一输入来源修改状态，恢复前的未完成手势也不能再次落到按钮。 */
#[test]
fn suspension_blocks_pointer_keyboard_and_accessibility_for_all_hosts() {
    let calls = Signal::new(0);
    let backs = Signal::new(0);
    let (count, back) = (calls.clone(), backs.clone());
    let mut app = Application::new(move |ui| {
        let count = count.clone();
        ui.button("OK").on_activate(move |_| {
            count.set(count.peek() + 1);
        });
        ui.slider();
    })
    .on_back(move || {
        back.set(back.peek() + 1);
        true
    });
    app.layout(window());
    let nodes = app.scene().semantics();
    let button = nodes
        .iter()
        .find(|node| node.role == SemanticRole::Button)
        .unwrap();
    let slider = nodes
        .iter()
        .find(|node| node.role == SemanticRole::Slider)
        .unwrap();
    let x = button.bounds.x + button.bounds.width / 2.;
    let y = button.bounds.y + button.bounds.height / 2.;
    let down = Pointer::Down { x, y };
    let up = Pointer::Up { x, y };
    app.pointer_at(down, 10);
    app.suspend();
    app.suspend();
    assert!(app.scene().is_suspended());
    assert!(!app.key(Key::Escape));
    assert!(!app.activate_semantic(&button.path));
    assert!(!app.adjust_semantic(&slider.path, true));
    assert!(!app.scene_mut().activate_semantic(&button.path));
    for event in [down, up] {
        assert!(!app.pointer_at(event, 45));
        assert!(!app.pen_at(event, 46));
        assert!(!app.touch_at(event, 47));
    }
    assert_eq!(app.frame_delay(), None);
    assert_eq!(app.take_sound(), None);
    assert_eq!(app.scene().time_ms(), 10);
    app.resume();
    app.pointer_at(up, 56);
    assert_eq!((calls.get(), backs.get()), (0, 0));
    assert!(app.activate_semantic(&button.path));
    assert_eq!(calls.get(), 1);
    assert_eq!(app.take_sound(), Some(Sound::Click));
    assert_eq!(app.take_sound(), None);
    /* 先退出辅助操作刚建立的焦点，下一次才由应用导航接收。 */
    assert!(app.key(Key::Escape));
    assert_eq!(backs.get(), 0);
    assert!(app.key(Key::Escape));
    assert_eq!(backs.get(), 1);
}

/** 跨窗口主音量独立，静音时丢弃的声音不会在恢复后补播。 */
#[test]
fn window_volume_and_frame_deadlines_are_local() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let received = seen.clone();
    let volume = Signal::new(37u8);
    let mut app = Application::new(|ui| {
        ui.button("Click");
    })
    .volume(&volume)
    .on_frame(move |t| {
        received.borrow_mut().push(t);
        (t < 100).then(|| 100 - t)
    });
    let second = Application::new(|ui| {
        ui.text("Other");
    });
    app.layout(window());
    app.tick(20);
    assert_eq!(app.frame_delay(), Some(80));
    app.tick(10);
    assert_eq!(seen.borrow().as_slice(), &[20, 20]);
    assert_eq!(app.sound_volume(), 37);
    volume.set(0);
    let path = app
        .scene()
        .semantics()
        .into_iter()
        .find(|n| n.role == SemanticRole::Button)
        .unwrap()
        .path;
    assert!(app.activate_semantic(&path));
    assert_eq!(app.take_sound(), None);
    volume.set(255);
    assert_eq!(app.sound_volume(), 100);
    assert_eq!(app.take_sound(), None);
    app.suspend();
    app.tick(500);
    assert_eq!(seen.borrow().len(), 2);
    assert_eq!(app.sound_volume(), 0);
    assert_eq!(second.sound_volume(), 100);
    assert_eq!(second.frame_delay(), None);
    app.resume();
    app.tick(550);
    assert_eq!(seen.borrow().as_slice(), &[20, 20, 550]);
    assert_eq!(app.frame_delay(), None);
}

/** 系统重连必须换用新会话编号，旧输入法的候选不写入业务绑定。 */
#[test]
fn pause_retires_the_ime_generation_and_cancels_preedit_without_blur() {
    use minecraftui::EditCommand;
    let text = Signal::new(String::from("A😀"));
    let source = text.clone();
    let mut app = Application::new(move |ui| {
        ui.text_field().bind_text(&source);
    });
    app.layout(window());
    let field = app
        .scene()
        .semantics()
        .into_iter()
        .find(|n| n.role == SemanticRole::TextField)
        .unwrap();
    assert!(app.activate_semantic(&field.path));
    assert!(app.edit_text(EditCommand::Select {
        anchor: 3,
        caret: 3
    }));
    assert!(app.edit_text(EditCommand::Preedit {
        text: "中文",
        cursor: None
    }));
    let old = app.text_state().unwrap();
    assert_eq!(old.composing, Some(3..5));
    app.suspend();
    assert!(!app.accepts_text());
    assert!(app.text_state().is_none());
    assert!(!app.input_text("ignored"));
    assert!(!app.edit_text(EditCommand::Submit));
    app.resume();
    let state = app.text_state().unwrap();
    assert_ne!(state.session, old.session);
    assert_eq!(state.text, "A😀");
    assert_eq!(state.composing, None);
    assert_eq!(text.get(), "A😀");
    assert!(app.input_text("B"));
    assert_eq!(text.get(), "A😀B");
}

/** 窗口之间不共享渲染选项，强制 CPU 时跳过直呈。 */
#[cfg(feature = "skia")]
#[test]
fn rendering_preferences_are_per_application() {
    let cpu = Application::new(|_| {})
        .with_render_mode(RenderMode::Cpu)
        .with_presentation_mode(PresentationMode::Swapchain);
    let gpu = Application::new(|_| {})
        .with_render_mode(RenderMode::Gpu)
        .with_presentation_mode(PresentationMode::Buffered);
    assert_eq!(cpu.render_mode(), RenderMode::Cpu);
    assert_eq!(cpu.presentation_mode(), PresentationMode::Swapchain);
    assert!(
        !cpu.presentation_mode()
            .prefers_swapchain(cpu.render_mode(), true)
    );
    assert_eq!(gpu.render_mode(), RenderMode::Gpu);
    assert_eq!(gpu.presentation_mode(), PresentationMode::Buffered);
}
