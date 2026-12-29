/*! 共享字段的单一取值规则，包含滑块写入和输入草稿的确认。 */
use minecraftui::{EditCommand, IntScale, Key, Pointer, prelude::*};
use std::{cell::RefCell, rc::Rc};

/** 检查离散范围覆盖负数、端点和大整数。 */
#[test]
fn discrete_ranges_include_negative_values_endpoints_and_large_integers() {
    let full = IntScale::new(i32::MIN..=i32::MAX, 1);
    assert_eq!(full.normalize(f64::from(i32::MAX)), Some(i32::MAX));
    assert_eq!(full.normalize(f64::NEG_INFINITY), None);
    let field = IntField::new(-15..=15, 5, -5);
    assert!(field.accept(-2.5));
    assert_eq!(field.get(), 0);
    assert!(!field.accept(f64::NAN));
    assert!(field.accept(60.));
    assert_eq!(field.get(), 15);
    assert_eq!(field.fraction(), 1.);
    field.reset();
    assert_eq!(field.get(), -5);
}

/** 验证两个编辑器提交相同步长并保留应用回调。 */
#[test]
fn both_editors_submit_the_same_step_without_intercepting_app_callbacks() {
    let field = IntField::new(0..=200, 5, 65);
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut ui = Ui::new();
    let slider = log.clone();
    ui.slider()
        .height(52.)
        .bind_field(&field)
        .range(0..=30)
        .segments(3)
        .on_commit(move |change| slider.borrow_mut().push(change.new_value));
    let input = log.clone();
    ui.number_input()
        .bind_field(&field)
        .max(30.)
        .step(11.)
        .on_change(move |change| input.borrow_mut().push(change.new_value));
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 300.,
        height: 180.,
    });
    let editor = scene
        .semantics()
        .into_iter()
        .find(|node| node.role == SemanticRole::TextField)
        .unwrap();
    assert!(scene.activate_semantic(&editor.path));
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("83"));
    assert_eq!(field.get(), 65);
    assert!(scene.key(Key::Enter));
    scene.tick(10);
    assert_eq!(field.get(), 85);
    assert_eq!(log.borrow().as_slice(), [85.]);
    assert!(scene.key(Key::Up));
    assert_eq!(field.get(), 90);
    assert_eq!(log.borrow().as_slice(), [85., 90.]);
    scene.pointer(Pointer::Down { x: 148., y: 22. });
    scene.pointer(Pointer::Up { x: 148., y: 22. });
    scene.tick(30);
    assert_eq!(field.get(), 100);
    assert_eq!(log.borrow().as_slice(), [85., 90., 100.]);
}

/** 取消字段绑定后，普通信号继续使用各控件自己的范围和步长。 */
#[test]
fn replacing_a_field_restores_the_controls_own_constraints() {
    let field = IntField::new(0..=200, 5, 65);
    let value = Signal::new(83.0);
    let mut ui = Ui::new();
    ui.slider()
        .range(0..=120)
        .step(10.)
        .bind_field(&field)
        .bind_value(&value)
        .on_change(|event| assert_eq!((event.old_value, event.new_value), (83., 90.)));
    ui.number_input()
        .step(1.)
        .bind_field(&field)
        .bind_value(&value);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 300.,
        height: 180.,
        ..Bounds::default()
    });
    scene.key(Key::Tab);
    scene.key(Key::Right);
    assert_eq!(value.get(), 90.);
    let editor = scene
        .semantics()
        .into_iter()
        .find(|node| node.role == SemanticRole::TextField)
        .unwrap();
    assert!(scene.activate_semantic(&editor.path));
    assert!(scene.key(Key::Up));
    assert_eq!(value.get(), 91.);
    assert_eq!(field.get(), 65);
}
