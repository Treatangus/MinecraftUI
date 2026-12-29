/*! 界面文字共享的字形回退、度量与单行排版缓存。 */

use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc, sync::OnceLock};

use minecraftui_runtime::{Bounds, LabelAlign, TextMeasurement, TextMetrics, UnicodeSegmentation};
use skia_safe::{Canvas, Font, FontMgr, FontStyle, Paint, Rect, Typeface};

/** 将文本段落转换为可测量和绘制的布局。 */
mod paragraph;
pub(crate) use paragraph::draw_paragraph;

/** 适合小字号的内置像素字体数据。 */
const FONT_FIVE: &[u8] = include_bytes!("../../../assets/fonts/Minecraft-Five.otf");
/** 基础界面使用的内置像素字体数据。 */
const FONT_SEVEN: &[u8] = include_bytes!("../../../assets/fonts/Minecraft-Seven.otf");
/** 适合标题的内置像素字体数据。 */
const FONT_TEN: &[u8] = include_bytes!("../../../assets/fonts/Minecraft-Ten.otf");
/** 内置的补充字形和段落字体数据。 */
const FONT_NOTO: &[u8] = include_bytes!("../../../assets/fonts/NotoSans.ttf");

/** 缓存五像素字体的加载结果。 */
static FIVE_FACE: OnceLock<Option<Typeface>> = OnceLock::new();
/** 缓存七像素字体的加载结果。 */
static SEVEN_FACE: OnceLock<Option<Typeface>> = OnceLock::new();
/** 缓存十像素字体的加载结果。 */
static TEN_FACE: OnceLock<Option<Typeface>> = OnceLock::new();
/** 缓存 Noto 回退字体的加载结果。 */
static NOTO_FACE: OnceLock<Option<Typeface>> = OnceLock::new();

/** 系统缺字回退可缓存的字符数量。 */
const FALLBACK_CAPACITY: usize = 128;
/** 单行文字排版缓存的条目上限。 */
const LABEL_CAPACITY: usize = 256;
/** 较长的单行文本不进入缓存，限制长期占用。 */
const MAX_CACHED_TEXT_BYTES: usize = 256;

thread_local! {
    /** 供当前界面线程的排版和绘制共用的文本引擎。 */
    static ENGINE: RefCell<TextEngine> = RefCell::new(TextEngine::default());
    /** 供当前线程共享的字体测量服务。 */
    static METRICS: Rc<TextMetrics> = Rc::new(
        TextMetrics::new(|text, size, width| {
            with_engine(|engine| engine.label(text, size, width).measurement)
        })
        .with_paragraphs(paragraph::measure),
    );
}

/** 为框架提供与 Skia 实际绘制一致的单行和段落度量服务。 */
pub fn text_metrics() -> Rc<TextMetrics> {
    METRICS.with(Rc::clone)
}

/** 在当前界面线程内借用对应的文字排版引擎。 */
pub(crate) fn with_engine<R>(use_engine: impl FnOnce(&mut TextEngine) -> R) -> R {
    ENGINE.with_borrow_mut(use_engine)
}

/** 释放当前界面线程中可重建的文字排版缓存。 */
pub(crate) fn trim() {
    paragraph::trim();
    with_engine(|engine| {
        engine.fallback = HashMap::new();
        engine.labels = HashMap::new();
        engine.label_count = 0;
    });
}

/** 单行绘制选择字形的策略。 */
#[derive(Clone, Copy)]
pub(crate) enum TextFace {
    /** 按字号选择内置像素字体。 */
    BySize,
    /** 使用统一的界面字体。 */
    Ui,
    /** 按加粗的正文字形绘制。 */
    BoldBody,
}

/** 线程内复用的字体查找、缺字回退与单行排版缓存。 */
#[derive(Default)]
pub(crate) struct TextEngine {
    /** 查找系统字体的 Skia 字体管理器。 */
    fonts: FontMgr,
    /** 按字符缓存的替代字体或缺失记录。 */
    fallback: HashMap<char, Option<Typeface>>,
    /** 按字号、可用宽度和文字内容索引的排版结果。 */
    labels: HashMap<(u32, u32), HashMap<Box<str>, Rc<TextLine>>>,
    /** 已经缓存的有效标签数量。 */
    label_count: usize,
}

impl TextEngine {
    /** 按字号和宽度获取合适的单行排版并限制缓存量。 */
    pub(crate) fn label(&mut self, text: &str, size: f32, width: f32) -> Rc<TextLine> {
        if text.is_empty() || !size.is_finite() || size <= 0.0 || width.is_nan() || width <= 0.0 {
            return Rc::new(TextLine::default());
        }
        if text.len() > MAX_CACHED_TEXT_BYTES {
            return Rc::new(self.fit(text, size, width));
        }
        let key = (size.to_bits(), width.to_bits());
        if let Some(line) = self.labels.get(&key).and_then(|labels| labels.get(text)) {
            return line.clone();
        }
        let line = Rc::new(self.fit(text, size, width));
        if self.label_count == LABEL_CAPACITY {
            self.labels.clear();
            self.label_count = 0;
        }
        self.labels
            .entry(key)
            .or_default()
            .insert(text.into(), line.clone());
        self.label_count += 1;
        line
    }

    /** 在不拆分完整字素的前提下将文字限制到可用宽度。 */
    fn fit(&mut self, text: &str, size: f32, width: f32) -> TextLine {
        let full = self.measure(text, size);
        if full.measurement.width() <= width {
            return full;
        }
        let mut fitted = self.measure("…", size);
        if fitted.measurement.width() > width {
            return TextLine::default();
        }
        /* 省略号永远位于扩展字素边界，不能留下半个表情或孤立的附加符。 */
        let boundaries: Vec<_> = text
            .grapheme_indices(true)
            .map(|(index, _)| index)
            .chain([text.len()])
            .collect();
        let mut fits = 0;
        let mut overflows = boundaries.len() - 1;
        while fits + 1 < overflows {
            let middle = fits + (overflows - fits) / 2;
            let end = boundaries[middle];
            let candidate = self.measure(&format!("{}…", &text[..end]), size);
            if candidate.measurement.width() <= width {
                fits = middle;
                fitted = candidate;
            } else {
                overflows = middle;
            }
        }
        fitted
    }

    /** 汇总各字体片段的推进量及字形外接边界。 */
    fn measure(&mut self, text: &str, size: f32) -> TextLine {
        let mut ink = Rect::default();
        let mut advance = 0.0;
        let mut runs = Vec::new();
        self.visit_runs(text, TextFace::Ui, size, |range, face| {
            let font = Font::new(face, size);
            let (width, mut bounds) = font.measure_str(&text[range.clone()], None);
            bounds.offset((advance, 0.0));
            ink.join(bounds);
            runs.push(TextRun {
                range,
                font,
                x: advance,
            });
            advance += width;
        });
        TextLine {
            text: text.into(),
            runs,
            measurement: TextMeasurement {
                advance,
                ink: Bounds {
                    x: ink.left,
                    y: ink.top,
                    width: ink.width(),
                    height: ink.height(),
                },
            },
        }
    }

    /** 按实际字体切分文字并依次访问字形片段。 */
    pub(crate) fn visit_runs(
        &mut self,
        text: &str,
        face: TextFace,
        size: f32,
        mut visit: impl FnMut(Range<usize>, Typeface),
    ) {
        let (primary_cache, primary_data) = match face {
            TextFace::Ui => (&SEVEN_FACE, FONT_SEVEN),
            TextFace::BoldBody => (&NOTO_FACE, FONT_NOTO),
            TextFace::BySize if size >= 28.0 => (&TEN_FACE, FONT_TEN),
            TextFace::BySize if size <= 14.0 => (&FIVE_FACE, FONT_FIVE),
            TextFace::BySize => (&SEVEN_FACE, FONT_SEVEN),
        };
        let primary = self.bundled(primary_cache, primary_data);
        let mut start = 0;
        let mut run_face: Option<Typeface> = None;
        for (index, character) in text.char_indices() {
            let glyph = character as i32;
            let face = primary
                .filter(|face| face.unichar_to_glyph(glyph) != 0)
                .cloned()
                .or_else(|| {
                    self.bundled(&NOTO_FACE, FONT_NOTO)
                        .filter(|face| face.unichar_to_glyph(glyph) != 0)
                        .cloned()
                })
                .or_else(|| self.system_fallback(character))
                .or_else(|| primary.cloned());
            if run_face.as_ref().map(|face| face.unique_id())
                != face.as_ref().map(|face| face.unique_id())
            {
                if let Some(previous) = run_face {
                    visit(start..index, previous);
                }
                start = index;
                run_face = face;
            }
        }
        if let Some(face) = run_face {
            visit(start..text.len(), face);
        }
    }

    /** 为指定字形策略匹配项目内置字体。 */
    fn bundled(
        &self,
        cache: &'static OnceLock<Option<Typeface>>,
        bytes: &'static [u8],
    ) -> Option<&'static Typeface> {
        cache
            .get_or_init(|| self.fonts.new_from_data(bytes, None))
            .as_ref()
    }

    /** 必要时从系统查找可显示缺失字符的字体。 */
    fn system_fallback(&mut self, character: char) -> Option<Typeface> {
        if let Some(face) = self.fallback.get(&character) {
            return face.clone();
        }
        if self.fallback.len() == FALLBACK_CAPACITY {
            self.fallback.clear();
        }
        let face = self.fonts.match_family_style_character(
            "sans-serif",
            FontStyle::normal(),
            &[],
            character as i32,
        );
        self.fallback.insert(character, face.clone());
        face
    }
}

/** 使用同一实际字体绘制的一段连续文字。 */
struct TextRun {
    /** 原始文字中由此字体覆盖的字节区间。 */
    range: Range<usize>,
    /** 实际采用的字形与字号。 */
    font: Font,
    /** 该片段相对于单行起点的水平偏移。 */
    x: f32,
}

/** 已经完成宽度处理和字体回退的单行文本。 */
#[derive(Default)]
pub(crate) struct TextLine {
    /** 宽度处理后的实际展示文字。 */
    text: Box<str>,
    /** 按绘制顺序排列的字体片段。 */
    runs: Vec<TextRun>,
    /** 涵盖前进距离与字形外伸的单行度量。 */
    measurement: TextMeasurement,
}

impl TextLine {
    /** 用常规字重绘制已经排版的单行文字。 */
    pub(crate) fn draw(
        &self,
        canvas: &Canvas,
        bounds: Bounds,
        size: f32,
        align: LabelAlign,
        paint: &Paint,
    ) {
        self.draw_weighted(canvas, bounds, size, align, paint, false);
    }

    /** 按指定字重和对齐位置复用各字体片段。 */
    pub(crate) fn draw_weighted(
        &self,
        canvas: &Canvas,
        bounds: Bounds,
        size: f32,
        align: LabelAlign,
        paint: &Paint,
        bold: bool,
    ) {
        let ink = self.measurement.ink;
        let left = bounds.x - self.measurement.left();
        let (x, baseline) = match align {
            LabelAlign::Start => (left, bounds.y + (bounds.height + size * 0.65) * 0.5),
            LabelAlign::End => (
                left + (bounds.width - self.measurement.width()).max(0.0),
                bounds.y + (bounds.height + size * 0.65) * 0.5,
            ),
            LabelAlign::TopStart => (left, bounds.y - ink.y),
            LabelAlign::Center => (
                bounds.x + (bounds.width - ink.width) * 0.5 - ink.x,
                bounds.y + (bounds.height - ink.height) * 0.5 - ink.y,
            ),
        };
        for run in &self.runs {
            let mut heavy;
            let font = if bold {
                heavy = run.font.clone();
                heavy.set_embolden(true);
                &heavy
            } else {
                &run.font
            };
            canvas.draw_str(
                &self.text[run.range.clone()],
                (x + run.x, baseline),
                font,
                paint,
            );
        }
    }
}
