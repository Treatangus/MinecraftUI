/*! 使用确定的逻辑时钟验证属性过渡、隐藏和命中。 */
use minecraftui::{Command, Easing, MotionSpec, Pointer, prelude::*};

/** 用于精确比较动画进度的线性过渡。 */
const LINEAR: MotionSpec = MotionSpec::new(100, Easing::Linear);

/** 在可控制时间的场景中挂载动画视图。 */
fn mount(view: impl FnOnce(&mut Ui)) -> Scene {
    let mut ui = Ui::new();
    view(&mut ui);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 360.,
        height: 380.,
    });
    scene.tick(0);
    scene
}

/** 验证动画边界与交互区域按同一时钟更新。 */
#[test]
fn animated_bounds_and_hot_regions_follow_the_same_clock() {
    let wide = Signal::new(false);
    let value = wide.clone();
    let count = Signal::new(0);
    let hits = count.clone();
    let mut scene = mount(|ui| {
        let height = value.clone();
        ui.button("active")
            .test_tag("active")
            .animate_width(
                Binding::derive(move || if value.get() { 220. } else { 100. }),
                LINEAR,
            )
            .animate_height(
                Binding::derive(move || if height.get() { 100. } else { 40. }),
                LINEAR,
            )
            .on_activate(move |_| {
                hits.set(hits.peek() + 1);
            });
        ui.text("next").test_tag("next");
    });
    let check = |scene: &Scene, width: f32, height: f32| {
        let area = scene.bounds_by_tag("active")[0];
        assert_eq!((area.width, area.height), (width, height));
        assert_eq!(scene.bounds_by_tag("next")[0].y, height);
        assert_eq!(
            scene
                .semantics()
                .into_iter()
                .find(|node| node.label == "active")
                .unwrap()
                .bounds,
            area
        );
    };
    check(&scene, 100., 40.);
    wide.set(true);
    scene.tick(10);
    assert_eq!(scene.frame_delay(), Some(0));
    scene.tick(60);
    check(&scene, 160., 70.);
    scene.pointer(Pointer::Down { x: 140., y: 55. });
    scene.pointer(Pointer::Up { x: 140., y: 55. });
    assert_eq!(count.get(), 1);
    wide.set(false);
    scene.tick(60);
    check(&scene, 160., 70.);
    scene.tick(110);
    check(&scene, 130., 55.);
    let mut settings = scene.interaction_settings();
    settings.animations_enabled = false;
    scene.set_interaction_settings(settings);
    scene.tick(112);
    check(&scene, 100., 40.);
    assert_eq!(count.get(), 1);
}

/** 检查折叠后释放空隙且展开时恢复原有局部状态。 */
#[test]
fn expansion_releases_the_gap_and_restores_the_same_local_value() {
    let visible = Signal::new(true);
    let signal = visible.clone();
    let mut scene = mount(|ui| {
        ui.column().gap(8.).content(|ui| {
            ui.column()
                .test_tag("folder")
                .animate_expansion(Binding::derive(move || signal.get()), LINEAR)
                .content(|ui| {
                    ui.switch().text("remembered").height(60.);
                });
            ui.text("next").test_tag("next");
        });
    });
    let next = |scene: &Scene| scene.bounds_by_tag("next")[0].y;
    assert_eq!(next(&scene), 68.);
    scene.pointer(Pointer::Down { x: 110., y: 25. });
    scene.pointer(Pointer::Up { x: 110., y: 25. });
    visible.set(false);
    scene.tick(1);
    scene.tick(51);
    assert_eq!(next(&scene), 38.);
    scene.tick(101);
    assert_eq!(next(&scene), 0.);
    assert!(scene.bounds_by_tag("folder").is_empty());
    visible.set(true);
    scene.tick(111);
    scene.tick(231);
    assert_eq!(next(&scene), 68.);
    assert!(
        scene
            .semantics()
            .iter()
            .any(|node| node.checked == Some(true))
    );
}

/** 确认隐藏或屏外属性无需安排动画帧。 */
#[test]
fn hidden_and_offscreen_properties_do_not_schedule_frames() {
    let value = Signal::new(0.);
    let alpha = value.clone();
    let signal = value.clone();
    let mut scene = mount(|ui| {
        ui.text("hidden")
            .visible(false)
            .animate_height(Binding::derive(move || signal.get()), LINEAR);
        ui.text("large").height(470.);
        ui.text("later")
            .test_tag("later")
            .animate_opacity(Binding::derive(move || alpha.get()), LINEAR);
    });
    value.set(1.);
    scene.tick(10);
    assert_eq!(scene.frame_delay(), None);
    scene.tick(140);
    scene.pointer(Pointer::Scroll { delta_y: -140. });
    scene.tick(150);
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    assert!(
        commands
            .iter()
            .any(|command| matches!(command,Command::LabelText{text,..} if text=="later"))
    );
    assert!(
        !commands
            .iter()
            .any(|command| matches!(command,Command::PushRoundedClip{opacity,..} if *opacity<255))
    );
}

/** 用绘制端实际收到的按压进度核对输入与动画时钟。 */
struct PressProbe;

/** 将按压值放入命令，便于校验自定义控件看到的实际进度。 */
impl minecraftui::Control for PressProbe {
    /** 保留可由指针命中的高度。 */
    fn height(&self) -> f32 {
        56.
    }
    /** 同时接收键盘和指针输入。 */
    fn focusable(&self) -> bool {
        true
    }
    /** 使用一条矩形命令的宽度记录实际进度。 */
    fn paint(&self, _: Bounds, state: minecraftui::VisualState, out: &mut Vec<Command>) {
        out.push(Command::Rect {
            x: 0.,
            y: 0.,
            width: state.press,
            height: 1.,
            color: u32::MAX,
        });
    }
}

/** 读取当前可见的按压动画进度。 */
fn press_value(scene: &Scene) -> f32 {
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    commands
        .iter()
        .find_map(|command| match command {
            Command::Rect {
                width,
                color: u32::MAX,
                ..
            } => Some(*width),
            _ => None,
        })
        .unwrap()
}

/** 检查按压从当前进度反向播放且禁用动画后无法重启。 */
#[test]
fn press_reverses_at_the_visible_value_and_cannot_restart_after_disabling_motion() {
    let mut scene = minecraftui::Column::new().child(PressProbe).mount();
    scene.layout(Bounds {
        width: 100.,
        height: 56.,
        ..Bounds::default()
    });
    let mut settings = scene.interaction_settings();
    settings.animation_scale = 2.;
    scene.set_interaction_settings(settings);
    assert!(scene.pointer_at(Pointer::Down { x: 12., y: 12. }, 10));
    scene.tick(110);
    let middle = press_value(&scene);
    assert_eq!(middle, 0.75);
    scene.pointer_at(Pointer::Up { x: 12., y: 12. }, 110);
    assert_eq!(press_value(&scene), middle);
    scene.tick(210);
    assert_eq!(press_value(&scene), 0.1875);
    settings.animations_enabled = false;
    scene.set_interaction_settings(settings);
    scene.tick(211);
    assert_eq!(press_value(&scene), 0.);
    assert_eq!(scene.frame_delay(), None);
    settings.animations_enabled = true;
    scene.set_interaction_settings(settings);
    scene.tick(212);
    assert_eq!(press_value(&scene), 0.);
    scene.pointer_at(Pointer::Down { x: 12., y: 12. }, 230);
    scene.tick(430);
    settings.animation_scale = 5.;
    scene.set_interaction_settings(settings);
    scene.tick(431);
    assert_eq!(press_value(&scene), 1.);
    assert_eq!(scene.frame_delay(), None);
}
