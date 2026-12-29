/*! 验证应用层组合控件的分组、换行、状态、输入与无障碍行为。 */
use minecraftui::*;
use minecraftui_gallery::settings;
use std::{cell::RefCell, rc::Rc};

/** 布局并绘制设置项测试场景。 */
fn render(scene: &mut Scene, width: f32) {
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width,
        height: 560.,
    });
}

/** 验证设置行与指示器共用一个语义目标和回调。 */
#[test]
fn setting_row_and_indicator_share_one_semantic_target_and_one_callback() {
    let enabled = Signal::new(false);
    let hits = Rc::new(RefCell::new(Vec::new()));
    let output = hits.clone();
    let mut ui = Ui::new();
    settings::switch_item(
        &mut ui,
        "Audio",
        Some("Background".into()),
        &enabled,
        false,
        move |event| output.borrow_mut().push(event),
    );
    let mut scene = ui.mount();
    render(&mut scene, 480.);
    let targets = scene
        .semantics()
        .into_iter()
        .filter(|node| node.role == SemanticRole::Switch)
        .collect::<Vec<_>>();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].description.as_deref(), Some("Background"));
    let bounds = targets[0].bounds;
    let y = bounds.y + bounds.height / 2.;
    for (x, expected) in [(30., true), (bounds.width - 42., false)] {
        scene.pointer(Pointer::Down { x, y });
        scene.pointer(Pointer::Up { x, y });
        render(&mut scene, 480.);
        assert_eq!(enabled.get(), expected);
        assert_eq!(scene.take_sound(), Some(Sound::Click));
        assert_eq!(scene.take_sound(), None);
    }
    assert!(scene.key(Key::Space));
    assert!(enabled.get());
    assert_eq!(hits.borrow().len(), 3);
    assert_eq!(hits.borrow()[2].source, InputSource::Keyboard);
    assert_eq!(scene.take_sound(), Some(Sound::Click));
    assert_eq!(scene.take_sound(), None);
}

/** 比较不同设置项下的分区密度和相邻分隔线。 */
#[test]
fn section_density_and_adjacent_dividers_are_independent_of_item_type() {
    /** 构建用于比较布局的设置分区。 */
    fn section(density: Density) -> Scene {
        let mut ui = Ui::new();
        ui.section()
            .test_tag("settings")
            .density(density)
            .content(|ui| {
                for title in ["one", "two"] {
                    ui.key(title, |ui| settings::information(ui, title, "Details"));
                }
                ui.button("Other");
                ui.column().grouped(12.).content(|ui| {
                    ui.text("End");
                });
            });
        let mut scene = ui.mount();
        render(&mut scene, 480.);
        scene
    }
    let compact = section(Density::Compact);
    let large = section(Density::Comfortable);
    let height = |scene: &Scene| scene.bounds_by_tag("settings")[0].height;
    assert!(height(&compact) < height(&large));
    assert!(
        compact
            .bounds_in_tag("settings", &["section", "content", "@separator-1", "dark"])
            .is_some()
    );
    assert!(
        compact
            .bounds_in_tag("settings", &["section", "content", "@separator-3"])
            .is_none()
    );
}

/** 核对窄屏重排保留尾部控件状态和焦点。 */
#[test]
fn narrow_reflow_keeps_trailing_controls_state_and_focus() {
    let mut ui = Ui::new();
    ui.row()
        .padding((12., 6.))
        .wrap(true)
        .gap(8.)
        .content(|ui| {
            settings::caption(
                ui,
                "Resolution calculation mode",
                Some("Select a rule".into()),
            );
            ui.switch()
                .width(150.)
                .test_tag("choice")
                .default_checked(false);
        });
    let mut scene = ui.mount();
    render(&mut scene, 480.);
    let initial = scene.bounds_by_tag("choice")[0];
    assert_eq!(initial.width, 150.);
    assert!(initial.x > 120.);
    scene.key(Key::Tab);
    scene.key(Key::Enter);
    render(&mut scene, 240.);
    let next = scene.bounds_by_tag("choice")[0];
    assert!(next.y > initial.y && next.x + next.width <= 240.);
    let target = scene
        .semantics()
        .into_iter()
        .find(|node| node.role == SemanticRole::Switch)
        .unwrap();
    assert!(target.focused);
    assert_eq!(target.checked, Some(true));
    render(&mut scene, 480.);
    assert_eq!(scene.bounds_by_tag("choice")[0], initial);
}

/** 检查灵敏度设置在重复声明、重排和条件节点变化后保持。 */
#[test]
fn sensitivity_survives_redeclaration_reflow_and_conditional_siblings() {
    use minecraftui_gallery::views::sensitivity::sensitivity;

    let options = Signal::new((false, false, false, 1_u8));
    let config = options.clone();
    let field = Rc::new(RefCell::new(None));
    let observed = field.clone();
    let mut ui = Ui::new();
    ui.view(move |ui| {
        let (zh, compact, help, record) = config.get();
        let density = if compact {
            Density::Compact
        } else {
            Density::Standard
        };
        ui.provide(density, |ui| {
            if help {
                ui.text("0 – 200%");
            }
            ui.key(record, |ui| {
                let value = ui.remember(|| IntField::new(0..=200, 5, 100));
                *observed.borrow_mut() = Some(value.clone());
                let padding = settings::padding(ui);
                ui.column().padding(padding).content(|ui| {
                    sensitivity(
                        ui,
                        if zh {
                            "鼠标灵敏度"
                        } else {
                            "Mouse sensitivity"
                        },
                        &value,
                    );
                });
            });
        });
    });
    let mut scene = ui.mount();
    render(&mut scene, 480.);
    let current = || field.borrow().as_ref().unwrap().get();
    assert_eq!(current(), 100);
    assert!(scene.key(Key::Tab));
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("135"));
    assert!(scene.key(Key::Enter));
    scene.tick(10);
    render(&mut scene, 480.);
    assert_eq!(current(), 135);
    let editor = scene
        .semantics()
        .into_iter()
        .find(|n| n.role == SemanticRole::TextField)
        .unwrap();
    assert!(scene.activate_semantic(&editor.path));
    assert!(scene.edit_text(EditCommand::Select {
        anchor: 3,
        caret: 1
    }));
    let session = scene.text_state().unwrap().session;
    for (width, zh, compact, help) in [
        (240., true, false, false),
        (240., true, true, true),
        (480., false, false, false),
    ] {
        options.set((zh, compact, help, 1));
        render(&mut scene, width);
        assert_eq!(current(), 135);
        let active = scene.text_state().expect("重声明保持输入焦点");
        assert_eq!(active.session, session);
        assert_eq!(active.text, "135");
        assert_eq!((active.anchor, active.caret), (3, 1));
    }
    options.set((true, true, false, 2));
    render(&mut scene, 480.);
    assert_eq!(current(), 100);
    assert!(scene.text_state().is_none());
}
