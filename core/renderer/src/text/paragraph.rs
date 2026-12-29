/*! 一个段落仅由同一套 SkParagraph 接口测量、命中与绘制。缓存不会跨 UI 线程传递。 */
use super::{FONT_NOTO, FONT_SEVEN, NOTO_FACE, SEVEN_FACE, with_engine};
use crate::color_argb;
use minecraftui_runtime::{
    Bounds, ClusterBox, FontFamily, FontWeight, LabelAlign, LayoutDirection, LineBox,
    ParagraphMetrics, TextBlock, TextOverflow, UnicodeSegmentation,
};
use skia_safe::{
    Canvas, FontMgr, FontStyle, Rect,
    textlayout::{
        FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, TextAlign, TextDecoration,
        TextDirection, TextStyle, TypefaceFontProvider,
    },
};
use std::{cell::RefCell, collections::VecDeque};

/** 当前界面线程允许复用的段落条目数。 */
const CAPACITY: usize = 48;
/** 允许进入段落缓存的单段文字字节上限。 */
const MAX_BYTES: usize = 4096;
/** 最多同时保留的字体家族集合数。 */
const MAX_FAMILIES: usize = 4;
thread_local! {
    /** 缓存当前线程复用的段落排版结果。 */
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/** 当前线程复用的字体集合及段落排版结果。 */
#[derive(Default)]
struct Cache {
    /** 按应用字体身份复用的 Skia 字体集合。 */
    fonts: VecDeque<(Option<FontFamily>, FontCollection)>,
    /** 最近使用的段落及其几何结果。 */
    entries: VecDeque<Entry>,
}

/** 在相同内容与宽度下共享的段落绘制和测量记录。 */
struct Entry {
    /** 组成此段落的样式片段和排版属性。 */
    block: TextBlock,
    /** 本次段落布局的可用宽度。 */
    width: f32,
    /** 可直接在相同宽度下复用的 Skia 段落。 */
    paragraph: Paragraph,
    /** 与绘制保持一致的字素和行信息。 */
    metrics: Option<ParagraphMetrics>,
}

impl Cache {
    /** 字体别名只在本段落的集合内生效。损坏的应用字体仍能退回内置链和系统字体。 */
    fn collection(&mut self, family: &Option<FontFamily>) -> FontCollection {
        if let Some(index) = self.fonts.iter().position(|entry| &entry.0 == family) {
            self.fonts.rotate_left(index);
            return self.fonts[0].1.clone();
        }
        let system = FontMgr::default();
        let mut provider = TypefaceFontProvider::new();
        if let Some(face) = family
            .as_ref()
            .and_then(|family| system.new_from_data(family.bytes(), None))
        {
            provider.register_typeface(face, "custom");
        }
        with_engine(|engine| {
            for (key, data, alias) in [
                (&SEVEN_FACE, FONT_SEVEN, "ore"),
                (&NOTO_FACE, FONT_NOTO, "noto"),
            ] {
                if let Some(face) = engine.bundled(key, data) {
                    provider.register_typeface(face.clone(), alias);
                }
            }
        });
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(FontMgr::from(provider));
        collection.set_default_font_manager(system, None);
        self.fonts.push_front((family.clone(), collection.clone()));
        self.fonts.truncate(MAX_FAMILIES);
        collection
    }

    /** 按段落内容与实际宽度复用排版，在未命中时建立新条目。 */
    fn use_entry<T>(
        &mut self,
        block: &TextBlock,
        width: f32,
        visit: impl FnOnce(&mut Entry) -> T,
    ) -> T {
        let width = if width.is_finite() {
            width.max(0.)
        } else {
            1_000_000.
        };
        if let Some(index) = self
            .entries
            .iter()
            .position(|item| item.width == width && item.block == *block)
        {
            let entry = self.entries.remove(index).unwrap();
            self.entries.push_front(entry);
            return visit(&mut self.entries[0]);
        }
        let mut paragraph = build(block, self.collection(&block.family));
        paragraph.layout(width);
        let mut entry = Entry {
            paragraph,
            width,
            block: block.clone(),
            metrics: None,
        };
        let result = visit(&mut entry);
        if block.spans.len() <= 128
            && block
                .spans
                .iter()
                .map(|span| span.text.len())
                .sum::<usize>()
                <= MAX_BYTES
        {
            self.entries.push_front(entry);
            self.entries.truncate(CAPACITY);
        }
        result
    }
}

/** 按样式片段、语言方向和宽度构造可测量的 SkParagraph 段落。 */
fn build(block: &TextBlock, collection: FontCollection) -> Paragraph {
    let mut style = ParagraphStyle::new();
    style
        .set_text_direction(if block.direction == LayoutDirection::Rtl {
            TextDirection::RTL
        } else {
            TextDirection::LTR
        })
        .set_text_align(match block.align {
            LabelAlign::Center => TextAlign::Center,
            LabelAlign::End => TextAlign::End,
            _ => TextAlign::Start,
        })
        .set_max_lines(block.max_lines.max(1));
    if block.overflow != TextOverflow::Clip && block.max_lines != usize::MAX {
        style.set_ellipsis("…");
    }
    let mut builder = ParagraphBuilder::new(&style, collection);
    for span in block.spans.iter() {
        let size = span.size.unwrap_or(block.size).max(1.);
        let mut text = TextStyle::new();
        let font = match (span.weight.unwrap_or(block.weight), span.italic) {
            (FontWeight::Normal, false) => FontStyle::normal(),
            (FontWeight::Bold, false) => FontStyle::bold(),
            (FontWeight::Normal, true) => FontStyle::italic(),
            (FontWeight::Bold, true) => FontStyle::bold_italic(),
        };
        let color = color_argb(span.color.unwrap_or(block.color));
        text.set_color(color)
            .set_font_size(size)
            .set_font_style(font)
            .set_font_families(&["custom", "ore", "noto", "sans-serif"])
            .set_height(block.line_height.max(size) / size)
            .set_height_override(true)
            .set_half_leading(true);
        let mut decoration = TextDecoration::empty();
        if span.underline {
            decoration |= TextDecoration::UNDERLINE;
        }
        if span.strikethrough {
            decoration |= TextDecoration::LINE_THROUGH;
        }
        text.set_decoration_type(decoration);
        text.set_decoration_color(color);
        builder.push_style(&text).add_text(&span.text).pop();
    }
    builder.build()
}

/** 从真实排版提取基线、行范围、字素位置和双向顺序。 */
fn geometry(paragraph: &mut Paragraph, plain: &str) -> ParagraphMetrics {
    let mut metrics = ParagraphMetrics {
        height: paragraph.height(),
        intrinsic_width: paragraph.max_intrinsic_width(),
        ..Default::default()
    };
    let mut top = 0.;
    for (index, line) in paragraph.get_line_metrics().iter().enumerate() {
        let visible = paragraph.get_actual_text_range(index, true);
        let bounds = Bounds {
            x: line.left as f32,
            y: top,
            width: line.width as f32,
            height: line.height as f32,
        };
        top += bounds.height;
        metrics.lines.push(LineBox {
            range: visible.start..visible.end,
            bounds,
            baseline: line.baseline as f32,
        });
    }
    /* Skia 的查询接口使用 UTF-16。公开几何按源串字节偏移返回，不拆开组合字符和 ZWJ 序列。 */
    let mut offset = 0;
    for (start, cluster) in plain.grapheme_indices(true) {
        let at = offset;
        offset += cluster.encode_utf16().count();
        if cluster.contains(['\n', '\r']) {
            continue;
        }
        let Some(info) = paragraph.get_glyph_info_at_utf16_offset(at) else {
            continue;
        };
        if info.is_ellipsis {
            continue;
        }
        let rect = info.grapheme_layout_bounds;
        metrics.clusters.push(ClusterBox {
            range: start..start + cluster.len(),
            rtl: info.text_direction == TextDirection::RTL,
            bounds: Bounds {
                x: rect.left,
                y: rect.top,
                width: rect.width(),
                height: rect.height(),
            },
        });
    }
    metrics
}

/** 读取段落排版结果并返回可供光标和命中共用的几何数据。 */
pub(super) fn measure(block: &TextBlock, width: f32) -> ParagraphMetrics {
    CACHE.with_borrow_mut(|cache| {
        cache.use_entry(block, width, |entry| {
            entry
                .metrics
                .get_or_insert_with(|| geometry(&mut entry.paragraph, &block.plain_text()))
                .clone()
        })
    })
}

/** 使用测量阶段的段落样式和宽度在指定位置绘制。 */
pub(crate) fn draw_paragraph(canvas: &Canvas, bounds: Bounds, block: &TextBlock) {
    if bounds.width <= 0. || bounds.height <= 0. {
        return;
    }
    CACHE.with_borrow_mut(|cache| {
        cache.use_entry(block, bounds.width, |entry| {
            let dy = if block.align == LabelAlign::TopStart {
                0.
            } else {
                (bounds.height - entry.paragraph.height()).max(0.) / 2.
            };
            canvas.save();
            canvas.clip_rect(
                Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height),
                None,
                false,
            );
            entry.paragraph.paint(canvas, (bounds.x, bounds.y + dy));
            canvas.restore();
        })
    });
}

/** 释放当前界面线程中可重建的文字排版缓存。 */
pub(super) fn trim() {
    CACHE.with_borrow_mut(|cache| *cache = Cache::default());
}
