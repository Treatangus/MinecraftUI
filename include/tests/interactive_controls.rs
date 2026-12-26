/*! 从公开入口验证表单控件、选择框和键盘交互。 */
use minecraftui::{
    Bounds, Command, Key, MinecraftNumberInputLayout, MinecraftSelectOption,
    MinecraftSelectPresentation, Pointer, Scene, Signal, Ui,
};
use std::{cell::Cell, rc::Rc};

fn mount(ui: Ui) -> Scene {
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.0,
        y: 0.0,
        width: 360.0,
        height: 600.0,
    });
    scene
}
fn click(scene: &mut Scene, x: f32, y: f32) {
    scene.pointer(Pointer::Down { x, y });
    scene.pointer(Pointer::Up { x, y });
    scene.tick(100);
}

#[test]
fn select_height_sizes_trigger_and_hitbox_without_resizing_options() {
    for height in [32.0, 40.0, 56.0] {
        let mut ui = Ui::new();
        let value = Signal::new(None);
        ui.select()
            .test_tag("s")
            .height(height)
            .bind_value(value.clone())
            .presentation(MinecraftSelectPresentation::Dropdown)
            .options(vec![
                MinecraftSelectOption::new("a", "A"),
                MinecraftSelectOption::new("b", "B"),
            ]);
        let mut scene = mount(ui);
        let bounds = scene.bounds_in_tag("s", &["select", "trigger"]).unwrap();
        assert_eq!(bounds.height, height);
        click(&mut scene, bounds.x + 16.0, bounds.y + height - 1.0);
        scene.key(Key::Enter);
        assert_eq!(value.get().as_deref(), Some("a"));
    }
}

#[test]
fn select_opens_from_the_entire_trailing_area_without_clearing() {
    let mut ui = Ui::new();
    let value = Signal::new(Some(String::from("a")));
    let calls = Rc::new(Cell::new(0));
    let event = calls.clone();
    ui.select()
        .test_tag("s")
        .height(34.0)
        .bind_value(value.clone())
        .options(vec![
            MinecraftSelectOption::new("a", "A"),
            MinecraftSelectOption::new("b", "B"),
        ])
        .on_change(move |event_data| {
            assert_eq!(event_data.new_value.as_deref(), Some("b"));
            event.set(event.get() + 1);
        });
    let mut scene = mount(ui);
    let trigger = scene.bounds_in_tag("s", &["select", "trigger"]).unwrap();
    assert!(
        scene
            .semantics()
            .iter()
            .all(|entry| !entry.path.iter().any(|s| s == "clear"))
    );
    click(
        &mut scene,
        trigger.x + trigger.width - 48.0,
        trigger.y + trigger.height * 0.5,
    );
    assert_eq!(value.get().as_deref(), Some("a"));
    assert_eq!(calls.get(), 0);
    scene.key(Key::Down);
    scene.key(Key::Enter);
    scene.tick(110);
    assert_eq!(value.get().as_deref(), Some("b"));
    assert_eq!(calls.get(), 1);
    assert!(scene.bounds_in_tag("s", &["select", "list"]).is_none());
}

#[test]
fn select_custom_content_keeps_a_single_trigger_and_readonly_is_inert() {
    let mut ui = Ui::new();
    let value = Signal::new(Some(String::from("a")));
    let readonly = Signal::new(Some(String::from("a")));
    ui.select()
        .test_tag("s")
        .height(32.0)
        .bind_value(value.clone())
        .current_content(|ui, option| {
            ui.text(option.title.clone()).test_tag("title");
        })
        .options(vec![
            MinecraftSelectOption::new("a", "A").description("First"),
            MinecraftSelectOption::new("b", "B"),
        ]);
    ui.select()
        .test_tag("locked")
        .height(32.0)
        .readonly(true)
        .bind_value(readonly.clone())
        .options(vec![MinecraftSelectOption::new("a", "A")]);
    let mut scene = mount(ui);
    let locked = scene
        .bounds_in_tag("locked", &["select", "trigger"])
        .unwrap();
    click(&mut scene, locked.x + locked.width - 40.0, locked.y + 16.0);
    assert!(scene.bounds_in_tag("locked", &["select", "list"]).is_none());
    assert_eq!(readonly.get().as_deref(), Some("a"));
    let trigger = scene.bounds_in_tag("s", &["select", "trigger"]).unwrap();
    click(&mut scene, trigger.x + 32.0, trigger.y + 16.0);
    scene.key(Key::Down);
    scene.key(Key::Enter);
    assert_eq!(value.get().as_deref(), Some("b"));
}

#[test]
fn scalar_draft_is_not_a_zero_and_optional_field_can_be_cleared() {
    let mut ui = Ui::new();
    let scalar = Signal::new(7.0);
    let optional = Signal::new(Some(8.0));
    ui.number_input()
        .test_tag("scalar")
        .layout(MinecraftNumberInputLayout::Basic)
        .bind_value(scalar.clone());
    ui.number_input()
        .test_tag("optional")
        .layout(MinecraftNumberInputLayout::Basic)
        .bind_value(optional.clone());
    let mut scene = mount(ui);
    for id in ["scalar", "optional"] {
        let bounds = scene.bounds_in_tag(id, &[]).unwrap();
        click(
            &mut scene,
            bounds.x + bounds.width - 10.0,
            bounds.y + bounds.height * 0.5,
        );
        scene.key(Key::End);
        scene.key(Key::Backspace);
        assert_eq!(scalar.get(), 7.0);
        scene.key(Key::Enter);
        scene.tick(210);
    }
    assert_eq!(scalar.get(), 7.0);
    assert_eq!(optional.get(), None);
}

#[test]
fn autocomplete_clear_resets_choice_and_reports_once() {
    let mut ui = Ui::new();
    let value = Signal::new(Some(String::from("a")));
    let cleared = Rc::new(Cell::new(0));
    let callback = cleared.clone();
    ui.autocomplete()
        .test_tag("ac")
        .clearable(true)
        .bind_value(value.clone())
        .options(vec![MinecraftSelectOption::new("a", "A")])
        .on_clear(move || callback.set(callback.get() + 1));
    let mut scene = mount(ui);
    let clear = scene
        .semantics()
        .into_iter()
        .find(|entry| entry.path.last().is_some_and(|s| s == "clear"))
        .unwrap();
    assert!(scene.activate_semantic(&clear.path));
    scene.tick(50);
    assert_eq!(value.get(), None);
    assert_eq!(cleared.get(), 1);
}

#[test]
fn repeat_is_cancelled_by_release_and_does_not_fire_an_extra_click() {
    let mut ui = Ui::new();
    let count = Rc::new(Cell::new(0));
    let c = count.clone();
    ui.button("+")
        .test_tag("repeat")
        .repeat(true)
        .on_activate(move |_| c.set(c.get() + 1));
    let mut scene = mount(ui);
    scene.pointer_at(Pointer::Down { x: 18.0, y: 16.0 }, 100);
    scene.tick(499);
    assert_eq!(count.get(), 0);
    scene.tick(500);
    scene.tick(590);
    assert_eq!(count.get(), 2);
    scene.pointer_at(Pointer::Up { x: 18.0, y: 16.0 }, 600);
    scene.tick(1000);
    assert_eq!(count.get(), 2);
    scene.pointer_at(Pointer::Down { x: 18.0, y: 16.0 }, 1100);
    scene.pointer_at(Pointer::Cancel, 1150);
    scene.tick(1700);
    assert_eq!(count.get(), 2);
}

#[test]
fn shared_f64_step_and_ticks_are_independent() {
    let mut ui = Ui::new();
    let value = Signal::new(1.25_f64);
    let commits = Rc::new(Cell::new(0));
    let committed = commits.clone();
    ui.slider()
        .test_tag("s")
        .range(0.0..=10.0)
        .step(0.25)
        .tick_interval(5.0)
        .show_tick_labels(true)
        .thumb_size((18.0, 28.0))
        .track_height(8.0)
        .bind_value(value.clone())
        .on_commit(move |change| {
            assert_ne!(change.old_value, change.new_value);
            committed.set(committed.get() + 1);
        });
    ui.number_input()
        .test_tag("n")
        .min(0.0)
        .max(10.0)
        .step(0.25)
        .layout(MinecraftNumberInputLayout::Horizontal)
        .suffix("%")
        .bind_value(value.clone());
    let mut scene = mount(ui);
    let slider = scene
        .semantics()
        .into_iter()
        .find(|node| node.test_tag.as_deref() == Some("s"))
        .unwrap();
    assert!(scene.adjust_semantic(&slider.path, true));
    assert_eq!(value.get(), 1.5);
    assert_eq!(commits.get(), 1);
    let n = scene.bounds_in_tag("n", &[]).unwrap();
    click(&mut scene, n.x + n.width - 15.0, n.y + n.height * 0.5);
    assert_eq!(value.get(), 1.75);
    assert_eq!(commits.get(), 1);
    click(&mut scene, n.x + 15.0, n.y + n.height * 0.5);
    assert_eq!(value.get(), 1.5);
}

#[test]
fn slider_tick_labels_leave_space_inside_the_frame_and_do_not_overlap() {
    for width in [142.0, 200.0, 360.0] {
        let mut ui = Ui::new();
        ui.slider()
            .test_tag("s")
            .width(width)
            .frame(true)
            .tick_interval(25.0)
            .show_tick_labels(true)
            .thumb_size((18.0, 28.0))
            .suffix("%");
        let scene = mount(ui);
        let control = scene.bounds_in_tag("s", &[]).unwrap();
        let mut paint = Vec::new();
        scene.paint(&mut paint);
        let labels = paint
            .iter()
            .filter_map(|cmd| match cmd {
                Command::LabelText { bounds, text, .. } if text.ends_with('%') => {
                    Some((text.as_str(), bounds))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(labels.first().unwrap().0, "0%");
        assert_eq!(labels.last().unwrap().0, "100%");
        if width == 360.0 {
            assert_eq!(labels.len(), 5);
        }
        for (_, bounds) in &labels {
            assert!(bounds.y + bounds.height <= control.y + control.height - 8.0);
        }
        for pair in labels.windows(2) {
            assert!(pair[0].1.x + pair[0].1.width <= pair[1].1.x);
        }
    }
}

#[test]
fn switch_icons_are_fixed_on_the_track_beneath_the_moving_thumb() {
    let mut ui = Ui::new();
    let checked = Signal::new(false);
    ui.switch()
        .test_tag("s")
        .checked_icon("mc-check-white")
        .unchecked_icon("mc-cross-white")
        .bind_checked(checked.clone());
    let mut scene = mount(ui);
    let icons = |scene: &Scene| {
        let mut paint = Vec::new();
        scene.paint(&mut paint);
        let icons = paint
            .iter()
            .enumerate()
            .filter_map(|(i, cmd)| match cmd {
                Command::IconPath { bounds, .. } | Command::IconPng { bounds, .. } => {
                    Some((i, *bounds))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let (i, right) = *icons.last().unwrap();
        let left = icons.first().unwrap().1;
        assert!(left.x + left.width < right.x);
        assert!(
            paint[i + 1..]
                .iter()
                .any(|c| matches!(c, Command::RectMatrix { .. }))
        );
        (left, right)
    };
    let off = icons(&scene);
    checked.set(true);
    scene.tick(100);
    scene.tick(600);
    assert_eq!(icons(&scene), off);
}

#[test]
fn segmented_drag_previews_without_writing_and_commits_once() {
    let mut ui = Ui::new();
    let value = Signal::new(0.0);
    let commits = Rc::new(Cell::new(0));
    let changes = Rc::new(Cell::new(0));
    let commit_count = commits.clone();
    let change_count = changes.clone();
    ui.slider()
        .test_tag("s")
        .range(0.0..=100.0)
        .segments(4)
        .bind_value(value.clone())
        .on_change(move |_| change_count.set(change_count.get() + 1))
        .on_commit(move |_| commit_count.set(commit_count.get() + 1));
    let mut scene = mount(ui);
    scene.pointer(Pointer::Down { x: 40.0, y: 22.0 });
    scene.pointer(Pointer::Move { x: 180.0, y: 22.0 });
    assert_eq!(value.get(), 0.0);
    scene.pointer(Pointer::Up { x: 180.0, y: 22.0 });
    assert_eq!(value.get(), 50.0);
    assert_eq!((commits.get(), changes.get()), (1, 1));
    value.set(75.0);
    scene.tick(30);
    assert_eq!((commits.get(), changes.get()), (1, 1));
}

#[test]
fn controlled_switch_requests_change_without_writing_to_reader() {
    let mut ui = Ui::new();
    let requests = Rc::new(Cell::new(0));
    let c = requests.clone();
    ui.switch()
        .test_tag("s")
        .checked(false)
        .on_change(move |change| {
            assert!(!change.old_value && change.new_value);
            c.set(c.get() + 1);
        });
    let mut scene = mount(ui);
    click(&mut scene, 18.0, 18.0);
    click(&mut scene, 18.0, 18.0);
    assert_eq!(requests.get(), 2);
}

#[test]
fn disabled_field_blocks_buttons_edits_and_range_controls() {
    let mut ui = Ui::new();
    let checked = Signal::new(false);
    let value = Signal::new(20.0);
    let toggle = checked.clone();
    let amount = value.clone();
    ui.form_field()
        .test_tag("field")
        .disabled(true)
        .content(move |ui| {
            ui.switch().test_tag("s").bind_checked(toggle.clone());
            ui.slider().test_tag("level").bind_value(amount.clone());
            ui.number_input()
                .test_tag("number")
                .bind_value(amount.clone());
        });
    let mut scene = mount(ui);
    for node in scene.semantics() {
        assert!(!scene.activate_semantic(&node.path));
        assert!(!scene.adjust_semantic(&node.path, true));
    }
    assert!(!checked.get());
    assert_eq!(value.get(), 20.0);
}

#[test]
fn animation_and_audio_preferences_do_not_disable_interaction() {
    let mut ui = Ui::new();
    let value = Signal::new(0.0);
    let checked = Signal::new(false);
    ui.switch().test_tag("s").bind_checked(checked.clone());
    ui.slider()
        .test_tag("level")
        .segments(4)
        .bind_value(value.clone());
    let mut scene = mount(ui);
    let mut settings = scene.interaction_settings();
    settings.animations_enabled = false;
    settings.sound_enabled = false;
    scene.set_interaction_settings(settings);
    scene.tick(1);
    click(&mut scene, 20.0, 20.0);
    assert!(checked.get());
    let slider = scene
        .semantics()
        .into_iter()
        .find(|node| node.test_tag.as_deref() == Some("level"))
        .unwrap();
    assert!(scene.adjust_semantic(&slider.path, true));
    scene.tick(145);
    scene.tick(200);
    assert_eq!(value.get(), 25.0);
    assert!(scene.take_sound().is_none());
    assert!(scene.frame_delay().is_none());
}

#[test]
fn switch_writes_only_to_the_current_writable_source() {
    let first = Signal::new(false);
    let second = Signal::new(false);
    let mode = Signal::new(0);
    let proposals = Signal::new(0);
    let (active, a, b, events) = (
        mode.clone(),
        first.clone(),
        second.clone(),
        proposals.clone(),
    );
    let mut ui = Ui::new();
    ui.view(move |ui| {
        let toggle = ui.switch().text("Notify");
        let toggle = match active.get() {
            1 => toggle.checked(&a),
            2 => toggle.bind_checked(&a),
            3 => toggle.bind_checked(&b),
            _ => toggle.default_checked(false),
        };
        let count = events.clone();
        toggle.on_change(move |_| {
            count.set(count.peek() + 1);
        });
    });
    let mut scene = mount(ui);
    let path = scene
        .semantics()
        .into_iter()
        .find(|node| node.label == "Notify")
        .unwrap()
        .path;
    for (step, expected) in [
        (0, (false, false)),
        (1, (false, false)),
        (2, (true, false)),
        (3, (true, true)),
        (4, (true, true)),
    ] {
        mode.set(step);
        assert!(scene.activate_semantic(&path));
        assert_eq!((first.peek(), second.peek()), expected);
        assert_eq!(proposals.peek(), step + 1);
    }
}
