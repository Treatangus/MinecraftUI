/*! 只读检查模式与普通输入分离，真实装饰开关与整行事件使用相同的命中代码。 */
#![cfg(feature = "inspector")]

use minecraftui::{Command, Key, Pointer, prelude::*};
use std::{cell::Cell, rc::Rc};

fn center(bounds: Bounds) -> (f32, f32) {
    (
        bounds.x + bounds.width * 0.5,
        bounds.y + bounds.height * 0.5,
    )
}

fn touch(app: &mut Application, (x, y): (f32, f32), ms: u64) {
    assert!(app.touch_at(Pointer::Down { x, y }, ms));
    assert!(app.touch_at(Pointer::Up { x, y }, ms + 1));
    app.tick(ms + 2);
}

fn label(commands: &[Command], expected: &str) -> Bounds {
    commands
        .iter()
        .find_map(|command| match command {
            Command::LabelText { bounds, text, .. } if text == expected => Some(*bounds),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少面板文案 {expected}"))
}

#[test]
fn target_keeps_the_real_row_semantics_and_inspection_does_not_edit() {
    let inspector = Inspector::new();
    let value = Signal::new(false);
    let row = value.clone();
    let shown = Signal::new(true);
    let visible = shown.clone();
    let mut app = Application::new(move |ui| {
        if visible.get() {
            ui.row()
                .height(68.)
                .padding(8.)
                .test_tag("single")
                .accessibility_label("secret business content")
                .bind_toggle(SemanticRole::Switch, &row, |_| {})
                .content(|ui| {
                    ui.switch().indicator(&row).test_tag("switch");
                    ui.button("Other").test_tag("other").width(120.);
                });
        }
    })
    .with_inspector(inspector.clone());
    app.resize(380., 800.);
    app.tick(0);
    let original = app.commands();
    let initial = app.scene().semantics();
    let path = initial
        .iter()
        .find(|n| n.role == SemanticRole::Switch)
        .unwrap()
        .path
        .clone();
    assert_eq!(
        initial
            .iter()
            .filter(|n| n.role == SemanticRole::Switch)
            .count(),
        1
    );
    let at = center(app.scene().bounds_by_tag("switch")[0]);
    let query = app.scene().inspect(Some((at.0, at.1, InputSource::Touch)));
    assert!(!format!("{query:?}").contains("secret business content"));
    assert_ne!(query.picked, query.target);
    assert!(inspector.snapshot().is_none());
    inspector.open();
    let overlay = app.commands();
    assert!(overlay.len() > original.len());
    assert!(label(&overlay, "Inspector").y > 380.);
    touch(&mut app, at, 12);
    let _ = app.commands();
    let picked = inspector.selected().unwrap();
    assert_eq!(picked.name, "MinecraftSwitch");
    assert!(picked.decorative && picked.bounds.width > 0.);
    assert_eq!(
        inspector.target().unwrap().test_tag.as_deref(),
        Some("single")
    );
    assert!(!app.activate_semantic(&path));
    assert!(!value.get());
    assert_eq!(app.take_sound(), None);
    assert_eq!(app.scene().semantics().len(), initial.len());
    let detail = app.commands();
    let frame = center(label(&detail, "Frame"));
    touch(&mut app, frame, 26);
    let sample = app.commands();
    label(&sample, "Refresh sample");
    touch(&mut app, center(label(&sample, "Tree")), 36);
    let tree = app.commands();
    let move_button = center(label(&tree, "Move"));
    touch(&mut app, move_button, 46);
    assert!(label(&app.commands(), "Inspector").y < 60.);
    shown.set(false);
    app.tick(55);
    let _ = app.commands();
    assert!(inspector.selected().is_none() && inspector.target().is_none());
    shown.set(true);
    app.tick(66);
    let _ = app.commands();
    assert!(inspector.selected().is_none());
    assert!(app.key(Key::Escape));
    assert!(!inspector.is_open() && inspector.snapshot().is_none());
    touch(&mut app, at, 75);
    assert!(value.get());
}

#[test]
fn overlay_uses_host_coordinates_keeps_focus_and_has_no_idle_frames() {
    let tool = Inspector::new();
    let changes = Rc::new(Cell::new(0));
    let count = changes.clone();
    let mut app = Application::new(move |ui| {
        let count = count.clone();
        ui.button("Content")
            .width(160.)
            .height(50.)
            .test_tag("one")
            .on_activate(move |_| {
                count.set(count.get() + 1);
            });
    })
    .with_inspector(tool.clone());
    app.resize(960., 550.);
    app.scene_mut().set_ui_scale(1.5);
    app.tick(0);
    assert!(app.key(Key::Tab));
    app.with_prepared_frame(10, |_, _| {});
    let wake = Rc::new(Cell::new(0));
    let count = wake.clone();
    app.set_frame_waker(Some(Rc::new(move || count.set(count.get() + 1))));
    tool.open();
    assert!(wake.get() > 0);
    let frame = app.with_prepared_frame(100, |_, commands| commands.to_vec());
    /* 同一时刻的宿主绘制与独立采样必须包含完全相同的检查面板。 */
    assert_eq!(app.commands(), frame);
    assert!(label(&frame, "Close").x > 600.);
    let (x, y) = center(app.scene().bounds_by_tag("one")[0]);
    touch(&mut app, (x * 1.5, y * 1.5), 110);
    let selected = app.commands();
    assert_eq!(tool.selected().unwrap().name, "MinecraftButton");
    assert_eq!(changes.get(), 0);
    assert!(!app.input_text("hidden"));
    touch(&mut app, center(label(&selected, "Close")), 130);
    assert!(!tool.is_open());
    app.with_prepared_frame(500, |_, _| {});
    assert_eq!(app.frame_delay(), None);
    assert!(app.scene().semantics().iter().any(|node| node.focused));
    assert!(app.key(Key::Enter));
    assert_eq!(changes.get(), 1);
}
