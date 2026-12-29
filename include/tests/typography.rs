/*! 组合式文本通过应用服务取字体和排版结果，并保留完整的辅助功能文案。 */
use minecraftui::{Command, FontWeight, prelude::*};
/** 验证局部字体和文本片段语义使用一致的正文。 */
#[test]
fn local_font_override_and_span_semantics_use_the_same_text() {
    let family = FontFamily::new("local", vec![]);
    let override_font = FontFamily::new("replacement", vec![]);
    let mut ui = Ui::new();
    ui.provide(family.clone(), |ui| {
        ui.text("Inherited")
            .typography(Typography::Heading)
            .font_size(21.);
        ui.rich_text([
            TextSpan::new("连").bold(true),
            TextSpan::new("接").color(0xff00ff00),
        ])
        .font_family(override_font.clone())
        .disabled(true);
    });
    ui.locale_provider().language("ar").content(|ui| {
        ui.text("مرحبا");
    });
    let mut app = Application::from_ui(ui);
    app.layout(Bounds {
        width: 320.,
        height: 200.,
        ..Default::default()
    });
    let mut commands = vec![];
    app.scene_mut().paint(&mut commands);
    let blocks = commands
        .iter()
        .filter_map(|cmd| match cmd {
            Command::Paragraph { block, .. } => Some(block),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0].family.as_ref(), Some(&family));
    assert_eq!(blocks[0].size, 21.);
    assert_eq!(blocks[0].weight, FontWeight::Bold);
    assert_eq!(blocks[1].family.as_ref(), Some(&override_font));
    assert_eq!(blocks[1].spans[1].color, None);
    assert_eq!(blocks[2].direction, LayoutDirection::Rtl);
    assert_eq!(blocks[2].family, None);
    assert!(app.scene().semantics().iter().any(|n| n.label == "连接"));
}

/** 验证只有方向性图标跟随最近的语言设置。 */
#[test]
fn only_directional_icons_follow_the_nearest_language() {
    let language = Signal::new("ar".to_owned());
    let mut ui = Ui::new();
    ui.locale_provider().language(&language).content(|ui| {
        ui.icon("mc-chevron-left");
        ui.icon("mc-chevron-right").mirror_in_rtl(false);
        ui.icon("mc-key-arrow-right");
        ui.svg_icon("M0 0H6V6Z");
        ui.svg_icon("M0 0H6V6Z").mirror_in_rtl(true);
        ui.row()
            .layout_direction(LayoutDirection::Ltr)
            .content(|ui| {
                ui.icon("mc-chevron-left");
            });
    });
    let mut app = Application::from_ui(ui);
    for (tag, count) in [("ar", 2), ("en", 0), ("he", 2)] {
        language.set(tag.to_owned());
        app.layout(Bounds {
            width: 280.,
            height: 300.,
            ..Default::default()
        });
        let mut commands = vec![];
        app.scene_mut().paint(&mut commands);
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, Command::PushMirrorX { .. }))
                .count(),
            count,
            "{tag}"
        );
    }
}

/** 比较不同缩放下直接绘制与声明式文本的逻辑测量结果。 */
#[test]
fn direct_and_dsl_text_remeasure_the_same_logical_size_at_each_scale() {
    let mut ui = Ui::new();
    ui.text("Font").font_size(16.).test_tag("dsl");
    ui.component(minecraftui::MinecraftText::new("Font").font_size(16.))
        .test_tag("direct");
    let mut scene = ui.mount();
    let mut heights = Vec::new();
    for scale in [1., 2., 1.] {
        scene.set_font_scale(scale);
        scene.layout(Bounds {
            width: 480.,
            height: 260.,
            ..Default::default()
        });
        let dsl = scene.bounds_by_tag("dsl")[0].height;
        assert_eq!(dsl, scene.bounds_by_tag("direct")[0].height);
        heights.push(dsl);
    }
    assert!(heights[1] > heights[0]);
    assert_eq!(heights[0], heights[2]);
}
