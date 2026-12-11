//! 界面文字共享的字形回退、度量与单行排版缓存。

use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc, sync::OnceLock};

use minecraftui_core::{Bounds, LabelAlign, TextMeasurement, TextMetrics};
use skia_safe::{Canvas, Font, FontMgr, FontStyle, Paint, Rect, Typeface};

const FONT_FIVE: &[u8] = include_bytes!("../../../../assets/fonts/Minecraft-Five.otf");
const FONT_SEVEN: &[u8] = include_bytes!("../../../../assets/fonts/Minecraft-Seven.otf");
const FONT_TEN: &[u8] = include_bytes!("../../../../assets/fonts/Minecraft-Ten.otf");
const FONT_NOTO: &[u8] = include_bytes!("../../../../assets/fonts/NotoSans.ttf");

static FIVE_FACE: OnceLock<Option<Typeface>> = OnceLock::new();
static SEVEN_FACE: OnceLock<Option<Typeface>> = OnceLock::new();
static TEN_FACE: OnceLock<Option<Typeface>> = OnceLock::new();
static NOTO_FACE: OnceLock<Option<Typeface>> = OnceLock::new();

const FALLBACK_CAPACITY: usize = 128;
const LABEL_CAPACITY: usize = 256;
const MAX_CACHED_TEXT_BYTES: usize = 256;

thread_local! {
    // 同一 UI 线程上的布局服务和 Skia 绘制复用已排版的文字。
    static ENGINE: RefCell<TextEngine> = RefCell::new(TextEngine::default());
}

pub fn text_metrics() -> Rc<TextMetrics> {
    Rc::new(TextMetrics::new(|text, size, width| {
        with_engine(|engine| engine.label(text, size, width).measurement)
    }))
}

pub(crate) fn with_engine<R>(use_engine: impl FnOnce(&mut TextEngine) -> R) -> R {
    ENGINE.with_borrow_mut(use_engine)
}

pub(crate) fn trim() {
    with_engine(|engine| {
        engine.fallback = HashMap::new();
        engine.labels = HashMap::new();
        engine.label_count = 0;
    });
}

#[derive(Clone, Copy)]
pub(crate) enum TextFace {
    BySize,
    Ui,
    BoldBody,
}

#[derive(Default)]
pub(crate) struct TextEngine {
    fonts: FontMgr,
    fallback: HashMap<char, Option<Typeface>>,
    labels: HashMap<(u32, u32), HashMap<Box<str>, Rc<TextLine>>>,
    label_count: usize,
}

impl TextEngine {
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

    fn fit(&mut self, text: &str, size: f32, width: f32) -> TextLine {
        let full = self.measure(text, size);
        if full.measurement.width() <= width {
            return full;
        }
        let mut fitted = self.measure("…", size);
        if fitted.measurement.width() > width {
            return TextLine::default();
        }
        // 在 UTF-8 字符边界间查找，避免对长文本逐个重测前缀。
        let mut fits = 0;
        let mut overflows = text.len();
        while fits + 1 < overflows {
            let middle = fits + (overflows - fits) / 2;
            let mut end = text.floor_char_boundary(middle);
            if end == fits {
                end = text.ceil_char_boundary(fits + 1);
            }
            if end >= overflows {
                break;
            }
            let candidate = self.measure(&format!("{}…", &text[..end]), size);
            if candidate.measurement.width() <= width {
                fits = end;
                fitted = candidate;
            } else {
                overflows = end;
            }
        }
        fitted
    }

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

    fn bundled(
        &self,
        cache: &'static OnceLock<Option<Typeface>>,
        bytes: &'static [u8],
    ) -> Option<&'static Typeface> {
        cache
            .get_or_init(|| self.fonts.new_from_data(bytes, None))
            .as_ref()
    }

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

struct TextRun {
    range: Range<usize>,
    font: Font,
    x: f32,
}

#[derive(Default)]
pub(crate) struct TextLine {
    text: Box<str>,
    runs: Vec<TextRun>,
    measurement: TextMeasurement,
}

impl TextLine {
    pub(crate) fn draw(
        &self,
        canvas: &Canvas,
        bounds: Bounds,
        size: f32,
        align: LabelAlign,
        paint: &Paint,
    ) {
        let ink = self.measurement.ink;
        let left = bounds.x - self.measurement.left();
        let (x, baseline) = match align {
            LabelAlign::Start => (left, bounds.y + (bounds.height + size * 0.65) * 0.5),
            LabelAlign::TopStart => (left, bounds.y - ink.y),
            LabelAlign::Center => (
                bounds.x + (bounds.width - ink.width) * 0.5 - ink.x,
                bounds.y + (bounds.height - ink.height) * 0.5 - ink.y,
            ),
        };
        for run in &self.runs {
            canvas.draw_str(
                &self.text[run.range.clone()],
                (x + run.x, baseline),
                &run.font,
                paint,
            );
        }
    }
}
