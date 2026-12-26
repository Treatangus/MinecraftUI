/*! 以应用使用的公开类型验证布局、主题、输入和绘制行为。 */
use minecraftui::{
    Binding, Bounds, Color, Command, FontWeight, Insets, InteractionSettings, Key, LabelAlign,
    Pointer, Scene, Signal, TextOverflow, Ui, Visibility,
};
use std::{cell::Cell, rc::Rc};

fn mount(ui: Ui) -> Scene {
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 320.,
        height: 480.,
        ..Default::default()
    });
    scene
}

#[test]
fn explicit_resources_and_insets_use_logical_units() {
    assert_eq!(Insets::from(4.0).top, 4.0);
    assert_eq!(Color::rgba(0x12, 0x34, 0x56, 0x78), Color::argb(0x78123456));
    let i: Insets = (12., 6.).into();
    assert_eq!((i.left, i.top, i.right, i.bottom), (12., 6., 12., 6.));
    let i: Insets = (1., 2., 3., 4.).into();
    assert_eq!((i.left, i.top, i.right, i.bottom), (1., 2., 3., 4.));
}

#[test]
fn hidden_keeps_its_slot_and_collapsed_releases_margins_and_spacing() {
    let state = Signal::new(Visibility::Visible);
    let mut ui = Ui::new();
    ui.column().test_tag("body").gap(6.).content(|ui| {
        ui.text("First").test_tag("first").height(24.);
        let state = state.clone();
        ui.button("Middle")
            .test_tag("middle")
            .height(40.)
            .margin((0., 5.))
            .visibility(Binding::derive(move || state.get()));
        ui.text("Last").test_tag("last").height(24.);
    });
    let mut scene = mount(ui);
    let y = |s: &Scene| s.bounds_in_tag("last", &[]).unwrap().y;
    assert_eq!(y(&scene), 86.);
    for (mode, expected) in [
        (Visibility::Hidden, 86.),
        (Visibility::Collapsed, 30.),
        (Visibility::Visible, 86.),
    ] {
        state.set(mode);
        scene.tick(1);
        assert_eq!(y(&scene), expected);
        assert_eq!(
            scene.semantics().iter().any(|s| s.label == "Middle"),
            mode == Visibility::Visible
        );
    }
}

#[test]
fn collapsed_row_does_not_consume_a_flex_share() {
    let mut ui = Ui::new();
    ui.row().test_tag("row").gap(8.).content(|ui| {
        ui.text("a").test_tag("a");
        ui.text("")
            .test_tag("b")
            .width(150.)
            .margin(12.)
            .visible(false);
        ui.text("c").test_tag("c");
    });
    let scene = mount(ui);
    assert_eq!(scene.bounds_in_tag("a", &[]).unwrap().width, 156.);
    assert_eq!(scene.bounds_in_tag("c", &[]).unwrap().x, 164.);
}

#[test]
fn decorated_editing_counts_scalars_clears_and_submits_once() {
    let mut ui = Ui::new();
    let text = Signal::new(String::new());
    let cleared = Rc::new(Cell::new(0));
    let submitted = Rc::new(Cell::new(0));
    let clear = cleared.clone();
    let submit = submitted.clone();
    ui.text_field()
        .test_tag("name")
        .title("Name")
        .prefix("ID")
        .max_length(3)
        .clearable(true)
        .show_counter(true)
        .bind_text(text.clone())
        .on_clear(move || clear.set(clear.get() + 1))
        .on_submit(move |v| {
            assert_eq!(v, "江河A");
            submit.set(submit.get() + 1);
        });
    let mut scene = mount(ui);
    assert!(scene.key(Key::Tab));
    assert!(scene.input_text("江河AB"));
    scene.tick(16);
    assert_eq!(text.peek(), "江河A");
    assert!(scene.key(Key::Enter));
    assert_eq!(submitted.get(), 1);
    let action = scene
        .semantics()
        .into_iter()
        .find(|n| n.path.last().is_some_and(|s| s == "clear"))
        .unwrap();
    assert!(scene.activate_semantic(&action.path));
    scene.tick(32);
    assert_eq!(text.peek(), "");
    assert_eq!(cleared.get(), 1);
}

#[test]
fn multiline_enter_and_control_enter_are_distinct() {
    let mut ui = Ui::new();
    let text = Signal::new(String::new());
    let submitted = Rc::new(Cell::new(false));
    let flag = submitted.clone();
    ui.text_area()
        .test_tag("notes")
        .min_rows(2)
        .max_rows(3)
        .auto_grow(true)
        .bind_text(text.clone())
        .on_submit(move |_| flag.set(true));
    let mut scene = mount(ui);
    assert!(scene.key(Key::Tab));
    scene.input_text("A");
    assert!(scene.key(Key::Enter));
    assert_eq!(text.peek(), "A\n");
    assert!(!submitted.get());
    assert!(scene.key(Key::ControlEnter));
    assert!(submitted.get());
    assert_eq!(text.peek(), "A\n");
}

#[test]
fn text_style_and_middle_ellipsis_keep_extension_and_full_label() {
    let mut ui = Ui::new();
    let title = "地图资源包-2026-01-01-abcdefg.zip";
    ui.text(title)
        .test_tag("file")
        .width(130.)
        .max_lines(1)
        .font_weight(FontWeight::Bold)
        .text_align(LabelAlign::End)
        .overflow(TextOverflow::MiddleEllipsis)
        .opacity(0.5)
        .accessibility_description("Filename");
    let scene = mount(ui);
    let mut paint = Vec::new();
    scene.paint(&mut paint);
    assert!(
        paint
            .iter()
            .any(|c| matches!(c, Command::PushRoundedClip { opacity: 128, .. }))
    );
    assert!(paint.iter().any(|c|matches!(c,Command::LabelText{text,align:LabelAlign::End,weight:FontWeight::Bold,..} if text.contains('…') && text.ends_with(".zip"))));
    assert!(
        scene
            .semantics()
            .iter()
            .any(|n| n.label == title && n.description.as_deref() == Some("Filename"))
    );
}

#[test]
fn per_node_sound_and_tooltip_delay() {
    let mut ui = Ui::new();
    ui.button("Open")
        .test_tag("demo")
        .height(40.)
        .sound(false)
        .tooltip("Open file");
    let mut scene = mount(ui);
    scene.set_interaction_settings(InteractionSettings {
        tooltip_delay: 200,
        ..Default::default()
    });
    scene.pointer(Pointer::Move { x: 8., y: 8. });
    let tip = |scene: &Scene| {
        let mut paint = vec![];
        scene.paint(&mut paint);
        paint
            .iter()
            .any(|c| matches!(c,Command::LabelText{text,..} if text=="Open file"))
    };
    scene.tick(1);
    assert!(!tip(&scene));
    scene.tick(210);
    assert!(tip(&scene));
    scene.pointer(Pointer::Down { x: 8., y: 8. });
    scene.pointer(Pointer::Up { x: 8., y: 8. });
    assert!(scene.take_sound().is_none());
}
