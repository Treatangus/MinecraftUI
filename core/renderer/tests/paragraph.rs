/*! 通过真实 Skia 检查双向文本、整字素的几何信息、样式与裁剪。 */
use minecraftui_renderer::{RenderMode, Renderer, text_metrics};
use minecraftui_runtime::{
    Bounds, Command, FontFamily, LayoutDirection, TextBlock, TextSpan, UnicodeSegmentation,
};
use std::sync::Arc;

/** 检查含组合符、代理对和双向文字的偏移均以源字节计。 */
#[test]
fn offsets_use_source_bytes_even_for_marks_surrogate_pairs_and_mixed_bidi() {
    let plain = "A e\u{301} 😃 中\nשלום abc";
    let mut block = TextBlock::new([TextSpan::new(plain)], 18.);
    block.direction = LayoutDirection::Rtl;
    let result = text_metrics().paragraph(&block, 320.);
    assert_eq!(result.lines.len(), 2, "{result:?}");
    for (line, expected) in result.lines.iter().zip(plain.lines()) {
        assert_eq!(
            plain.get(line.range.clone()).map(str::trim_end),
            Some(expected),
            "{line:?}"
        );
        assert!(line.baseline > line.bounds.y);
    }
    let actual = result
        .clusters
        .iter()
        .map(|c| &plain[c.range.clone()])
        .collect::<Vec<_>>();
    let expected = plain
        .graphemes(true)
        .filter(|s| *s != "\n")
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    let hebrew = result
        .clusters
        .iter()
        .find(|c| &plain[c.range.clone()] == "ש")
        .unwrap();
    assert!(hebrew.rtl);
    assert!(result.caret(hebrew.range.start).x > result.caret(hebrew.range.end).x);
    let accent = plain.find('e').unwrap();
    assert_eq!(result.caret(accent), result.caret(accent + 1));
    assert_eq!(result.selection(accent + 1..accent + 2).len(), 1);
    let first = &result.clusters[0];
    let bounds = first.bounds;
    assert_eq!(
        result.hit_test(bounds.x + 0.1 * bounds.width, bounds.y + bounds.height / 2.),
        0
    );
}

/** 验证换行和行数限制使用相同的可见范围。 */
#[test]
fn wrap_and_clamp_share_the_same_visible_range() {
    let text = "word word word long long words";
    let mut block = TextBlock::new([TextSpan::new(text)], 16.);
    let service = text_metrics();
    let narrow = service.paragraph(&block, 90.);
    let wide = service.paragraph(&block, 800.);
    assert!(narrow.lines.len() > 2);
    assert_eq!(wide.lines.len(), 1);
    assert!(narrow.height > wide.height);
    block.max_lines = 1;
    let clamp = service.paragraph(&block, 90.);
    assert_eq!(clamp.lines.len(), 1);
    assert!(clamp.lines[0].range.end < text.len());
    assert!(
        clamp
            .clusters
            .iter()
            .all(|item| item.range.end <= clamp.lines[0].range.end),
        "{clamp:?}"
    );
    assert_eq!(clamp, service.paragraph(&block, 90.));
}

/** 核对段落绘制遵守样式、裁剪和字体回退。 */
#[test]
fn draw_respects_style_clip_and_font_fallback() {
    let mut block = TextBlock::new(
        [
            TextSpan::new("RED").color(0xffff0000).underline(true),
            TextSpan::new("BLUE").color(0xff0000ff).italic(true),
        ],
        18.,
    );
    block.family = Some(FontFamily::new("testing", vec![1, 2, 3]));
    let bounds = Bounds {
        x: 7.,
        y: 7.,
        width: 145.,
        height: 28.,
    };
    let metrics = text_metrics().paragraph(&block, bounds.width);
    assert!(metrics.intrinsic_width > 20.);
    let mut pixels = vec![0; 160 * 48 * 4];
    let mut renderer = Renderer::with_mode(RenderMode::Cpu);
    assert!(renderer.draw(
        &[Command::Paragraph {
            bounds,
            block: Arc::new(block)
        }],
        &mut pixels,
        160,
        48,
        640,
        1.
    ));
    let mut colors = [false; 2];
    for (i, rgba) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if rgba[0] < 180 && rgba[2] < 180 {
            continue;
        }
        assert!((7..152).contains(&(i % 160)) && (7..35).contains(&(i / 160)));
        colors[0] |= rgba[0] > 180 && rgba[2] < 50;
        colors[1] |= rgba[2] > 180 && rgba[0] < 50;
    }
    assert_eq!(colors, [true, true]);
}
