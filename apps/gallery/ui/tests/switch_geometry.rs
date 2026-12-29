/*! 对比同一原生开关在标准表单与组合行中的逐像素输出。 */
use minecraftui::{Bounds, Length, Signal, Ui};
use minecraftui::{RenderMode, Renderer};

/** 记录开关示例的绘制命令。 */
fn draw(
    checked: bool,
    disabled: bool,
    icons: bool,
    width: Option<f32>,
    embedded: bool,
) -> (Vec<u8>, Bounds) {
    let mut ui = Ui::new();
    let value = Signal::new(checked);
    ui.row().height(40.).content(|ui| {
        let switch = ui
            .switch()
            .frame(false)
            .test_tag("switch")
            .height(40.)
            .disabled(disabled);
        let switch = if icons {
            switch
                .checked_icon("mc-check-white")
                .unchecked_icon("mc-cross-white")
        } else {
            switch
        };
        if embedded {
            switch
                .indicator(&value)
                .width(width.map_or(Length::Auto, Length::Px));
        } else {
            switch.text("Reference").width(200.).bind_checked(value);
        }
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 200.,
        height: 40.,
        ..Bounds::default()
    });
    scene.tick(1200);
    let bounds = scene.bounds_by_tag("switch")[0];
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    let mut pixels = vec![0; 200 * 40 * 4];
    assert!(Renderer::with_mode(RenderMode::Cpu).draw(&commands, &mut pixels, 200, 40, 800, 1.));
    (pixels, bounds)
}

/** 比较独立与嵌入开关的轨道、滑钮、阴影和标记。 */
#[test]
fn native_and_embedded_switches_have_identical_track_thumb_shadow_and_marks() {
    for checked in [false, true] {
        for disabled in [false, true] {
            for icons in [false, true] {
                let (reference, _) = draw(checked, disabled, icons, None, false);
                for width in [None, Some(64.), Some(66.), Some(76.)] {
                    let (item, bounds) = draw(checked, disabled, icons, width, true);
                    assert_eq!(bounds.width, width.unwrap_or(66.));
                    let left = (bounds.x + (bounds.width - 62.) / 2.) as usize;
                    for row in 0..40 {
                        let origin = row * 200;
                        assert_eq!(
                            &reference[(origin + 127) * 4..(origin + 189) * 4],
                            &item[(origin + left) * 4..(origin + left + 62) * 4],
                            "different switch on row {row}, checked={checked}, disabled={disabled}, icons={icons}, width={width:?}"
                        );
                    }
                }
            }
        }
    }
}

/** 验证分区继承面板表面且可显式绘制外框。 */
#[test]
fn section_inside_panel_inherits_surface_but_explicit_frame_still_paints() {
    for framed in [false, true] {
        let mut ui = Ui::new();
        ui.panel().content(move |ui| {
            let section = ui.section().test_tag("nested");
            let section = if framed { section.frame(true) } else { section };
            section.content(|ui| {
                ui.text("Item").height(56.);
            });
        });
        let mut scene = ui.mount();
        scene.layout(Bounds {
            width: 300.,
            height: 120.,
            ..Bounds::default()
        });
        let mut commands = vec![];
        scene.paint(&mut commands);
        let mut pixels = vec![0; 300 * 120 * 4];
        assert!(Renderer::with_mode(RenderMode::Cpu).draw(
            &commands,
            &mut pixels,
            300,
            120,
            1200,
            1.
        ));
        let bounds = scene.bounds_by_tag("nested")[0];
        let y = (bounds.y + bounds.height / 2.) as usize;
        let sample = |x: usize| &pixels[(y * 300 + x) * 4..(y * 300 + x) * 4 + 4];
        assert_eq!(sample(8), [0x31, 0x32, 0x33, 0xff]);
        assert_eq!(sample(8) == sample(218), !framed);
    }
}
