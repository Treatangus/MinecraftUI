mod icons;
mod images;
mod retained;
mod text;
mod texture;

pub use images::decode_png_texture;
pub use retained::{FrameUpdate, RetainedFrame};
pub use text::text_metrics;

use std::sync::Once;

use icons::IconCache;
use images::PngCache;
use minecraftui_core::{Bounds, Command, FormattedTextRun, LabelAlign};
use skia_safe::{
    AlphaType, Canvas, Color, ColorSpace, ColorType, Font, ImageInfo, Matrix, Paint, PaintStyle,
    RRect, Rect, Typeface, graphics, surfaces,
};
use text::{TextFace, with_engine};
use texture::TextureCache;

pub const MAX_FRAME_BYTES: usize = 256 * 1024 * 1024;

pub const NOTO_LICENSE: &str = include_str!("../../../../assets/fonts/OFL.txt");
pub const MCUI_ICON_LICENSE: &str = include_str!("../../../../assets/icons/LICENSE");

const MAX_GLYPH_CACHE_BYTES: usize = 16 * 1024 * 1024;
static GLYPH_CACHE_BUDGET: Once = Once::new();

#[derive(Clone, Copy)]
struct TextPaintStyle {
    face: TextFace,
    italic: bool,
    shadow_offset: f32,
    measure_tail: bool,
}

impl TextPaintStyle {
    fn plain(fixed_face: bool) -> Self {
        Self {
            face: if fixed_face {
                TextFace::Ui
            } else {
                TextFace::BySize
            },
            italic: false,
            shadow_offset: 0.0,
            measure_tail: false,
        }
    }

    fn font(self, face: Typeface, size: f32) -> Font {
        let mut font = Font::new(face, size);
        font.set_embolden(matches!(self.face, TextFace::BoldBody));
        if self.italic {
            font.set_skew_x(-0.25);
        }
        font
    }
}

pub struct Renderer {
    icons: IconCache,
    images: PngCache,
    textures: TextureCache,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        GLYPH_CACHE_BUDGET.call_once(|| {
            if graphics::font_cache_limit() > MAX_GLYPH_CACHE_BYTES {
                graphics::set_font_cache_limit(MAX_GLYPH_CACHE_BYTES);
            }
        });
        Self {
            icons: IconCache::default(),
            images: PngCache::default(),
            textures: TextureCache::default(),
        }
    }

    pub fn trim(&mut self) {
        text::trim();
        self.icons = IconCache::default();
        self.images = PngCache::default();
        self.textures = TextureCache::default();
        graphics::purge_font_cache();
    }

    /// 绘制到 sRGB 的 RGBA8 表面，输出底色全不透明。
    pub fn draw(
        &mut self,
        list: &[Command],
        pixels: &mut [u8],
        width: usize,
        height: usize,
        row_bytes: usize,
        scale: f32,
    ) -> bool {
        self.draw_frame(
            list,
            pixels,
            width,
            height,
            row_bytes,
            scale,
            FrameUpdate::Full,
        )
    }

    fn draw_frame(
        &mut self,
        list: &[Command],
        pixels: &mut [u8],
        width: usize,
        height: usize,
        row_bytes: usize,
        scale: f32,
        update: FrameUpdate,
    ) -> bool {
        // 在包装宿主缓冲区之前校验尺寸、步幅和内存预算。
        let Some(minimum_row) = width.checked_mul(4) else {
            return false;
        };
        let Some(required_bytes) = row_bytes.checked_mul(height) else {
            return false;
        };
        let (Ok(width), Ok(height)) = (i32::try_from(width), i32::try_from(height)) else {
            return false;
        };
        if width == 0
            || height == 0
            || row_bytes < minimum_row
            || required_bytes > pixels.len()
            || required_bytes > MAX_FRAME_BYTES
            || !scale.is_finite()
            || scale <= 0.0
        {
            return false;
        }
        let info = ImageInfo::new(
            (width, height),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let Some(mut surface) = surfaces::wrap_pixels(&info, pixels, row_bytes, None) else {
            return false;
        };
        let canvas = surface.canvas();
        // 在设备坐标下限定清屏与重绘范围，再应用窗口和应用自身的缩放。
        if let FrameUpdate::Region {
            left,
            top,
            right,
            bottom,
        } = update
        {
            canvas.clip_rect(
                Rect::new(left as f32, top as f32, right as f32, bottom as f32),
                None,
                false,
            );
        }
        canvas.clear(Color::from_argb(255, 72, 73, 74));
        canvas.scale((scale, scale));

        let mut paint = Paint::default();
        let mut transform = canvas.local_to_device_as_3x3();
        let frame_save_count = canvas.save_count();
        let mut commands = list.iter();
        while let Some(command) = commands.next() {
            match command {
                Command::PushClip(bounds) => {
                    canvas.save();
                    canvas.clip_rect(
                        Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height),
                        None,
                        false,
                    );
                }
                Command::PopClip | Command::PopTransform => {
                    if canvas.save_count() > frame_save_count {
                        canvas.restore();
                        if matches!(command, Command::PopTransform) {
                            transform = canvas.local_to_device_as_3x3();
                        }
                    }
                }
                Command::PushRotation { center, degrees } => {
                    canvas.save();
                    canvas.rotate(*degrees, Some((*center).into()));
                    transform = canvas.local_to_device_as_3x3();
                }
                Command::PushTranslation { x, y } => {
                    canvas.save();
                    canvas.translate((*x, *y));
                    transform = canvas.local_to_device_as_3x3();
                }
                Command::PushScale { scale } => {
                    canvas.save();
                    if scale.is_finite() && *scale > 0.0 {
                        canvas.scale((*scale, *scale));
                        transform = canvas.local_to_device_as_3x3();
                    }
                }
                Command::PushRoundedClip {
                    bounds,
                    radius,
                    opacity,
                } => {
                    let rect = Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height);
                    if *opacity == 255 {
                        canvas.save();
                    } else {
                        canvas.save_layer_alpha(rect, u32::from(*opacity));
                    }
                    let round = RRect::new_rect_xy(rect, *radius, *radius);
                    canvas.clip_rrect(round, None, *radius > 0.0);
                }
                Command::Rect {
                    x,
                    y,
                    width,
                    height,
                    color,
                } if *width > 0.0 && *height > 0.0 => {
                    paint.set_anti_alias(false);
                    paint.set_color(color_argb(*color));
                    let (x, y) = snap_edges(&transform, [*x, x + width], [*y, y + height]);
                    canvas.draw_rect(Rect::new(x[0], y[0], x[1], y[1]), &paint);
                }
                Command::RoundedRect {
                    bounds,
                    radius,
                    color,
                    stroke,
                } if bounds.width > 0.0 && bounds.height > 0.0 && *color >> 24 != 0 => {
                    let half = stroke.max(0.0).min(bounds.width.min(bounds.height)) * 0.5;
                    let rect = Rect::from_xywh(
                        bounds.x + half,
                        bounds.y + half,
                        bounds.width - 2.0 * half,
                        bounds.height - 2.0 * half,
                    );
                    let radius = (radius - half).max(0.0);
                    let round = RRect::new_rect_xy(rect, radius, radius);
                    paint.set_anti_alias(radius > 0.0);
                    paint.set_color(color_argb(*color));
                    if half > 0.0 {
                        paint
                            .set_style(PaintStyle::Stroke)
                            .set_stroke_width(2.0 * half);
                    }
                    canvas.draw_rrect(round, &paint);
                    paint.set_style(PaintStyle::Fill);
                }
                Command::RectMatrix { x, y, colors } => {
                    paint.set_anti_alias(false);
                    // 相邻矩阵单元共用像素边界，避免非整数缩放时出现缝隙。
                    let (x, y) = snap_edges(&transform, *x, *y);
                    for (row, colors) in colors.iter().enumerate() {
                        for (column, color) in colors.iter().enumerate() {
                            if *color >> 24 != 0 && x[column] < x[column + 1] && y[row] < y[row + 1]
                            {
                                paint.set_color(color_argb(*color));
                                canvas.draw_rect(
                                    Rect::new(x[column], y[row], x[column + 1], y[row + 1]),
                                    &paint,
                                );
                            }
                        }
                    }
                }
                Command::IconPath {
                    bounds,
                    view_size,
                    path,
                    color,
                } => self
                    .icons
                    .draw_path(canvas, *bounds, *view_size, path, *color),
                Command::IconPixels {
                    bounds,
                    view_box,
                    path,
                    pixel_size,
                    color,
                } => self
                    .icons
                    .draw_pixels(canvas, *bounds, *view_box, path, *pixel_size, *color),
                Command::IconPng { bounds, png } => self.icons.draw_png(canvas, *bounds, png),
                Command::PngImage {
                    bounds,
                    png,
                    fallback_commands,
                } => {
                    if self.images.draw(canvas, *bounds, png) && *fallback_commands > 0 {
                        let _ = commands.nth(*fallback_commands - 1);
                    }
                }
                Command::TexturedQuads { texture, quads } => {
                    self.textures.draw(canvas, texture, quads);
                }
                Command::Text {
                    x,
                    y,
                    text,
                    size,
                    color,
                }
                | Command::StyledText {
                    x,
                    y,
                    text,
                    size,
                    color,
                } if !text.is_empty() && size.is_finite() && *size > 0.0 => {
                    paint.set_anti_alias(true);
                    paint.set_color(color_argb(*color));
                    let fixed_face = matches!(command, Command::StyledText { .. });
                    self.draw_text(
                        canvas,
                        text,
                        (*x, *y),
                        *size,
                        TextPaintStyle::plain(fixed_face),
                        &paint,
                    );
                }
                Command::CenteredText {
                    center,
                    text,
                    size,
                    color,
                } if !text.is_empty() && size.is_finite() && *size > 0.0 => {
                    paint.set_anti_alias(true);
                    paint.set_color(color_argb(*color));
                    with_engine(|engine| {
                        engine.label(text, *size, f32::INFINITY).draw(
                            canvas,
                            Bounds {
                                x: center.0,
                                y: center.1,
                                ..Bounds::default()
                            },
                            *size,
                            LabelAlign::Center,
                            &paint,
                        );
                    });
                }
                Command::LabelText {
                    bounds,
                    text,
                    size,
                    color,
                    align,
                } => {
                    paint.set_anti_alias(true);
                    paint.set_color(color_argb(*color));
                    with_engine(|engine| {
                        engine
                            .label(text, *size, bounds.width)
                            .draw(canvas, *bounds, *size, *align, &paint);
                    });
                }
                Command::FormattedText {
                    x,
                    baseline,
                    width,
                    size,
                    runs,
                    obfuscation_phase,
                } if width.is_finite() && *width > 0.0 && size.is_finite() && *size > 0.0 => {
                    self.draw_formatted_text(
                        canvas,
                        runs,
                        (*x, *baseline),
                        *width,
                        *size,
                        *obfuscation_phase,
                        &mut paint,
                    );
                }
                _ => {}
            }
        }
        canvas.restore_to_count(frame_save_count);
        true
    }

    fn draw_text(
        &mut self,
        canvas: &Canvas,
        text: &str,
        (mut pen, baseline): (f32, f32),
        size: f32,
        style: TextPaintStyle,
        paint: &Paint,
    ) -> f32 {
        with_engine(|engine| {
            engine.visit_runs(text, style.face, size, |range, face| {
                let last = range.end == text.len();
                let run = &text[range];
                let font = style.font(face, size);
                paint_glyph_run(
                    canvas,
                    run,
                    (pen, baseline),
                    &font,
                    paint,
                    style.shadow_offset,
                );
                if !last || style.measure_tail {
                    pen += font.measure_str(run, None).0;
                }
            });
        });
        pen
    }

    fn draw_formatted_text(
        &mut self,
        canvas: &Canvas,
        runs: &[FormattedTextRun],
        (mut x, baseline): (f32, f32),
        width: f32,
        size: f32,
        obfuscation_phase: Option<u8>,
        paint: &mut Paint,
    ) {
        let right = x + width;
        for run in runs {
            if x >= right {
                break;
            }
            let style = run.style;
            let (opacity, shift) = if style.obfuscated {
                match obfuscation_phase {
                    Some(0) => (0.72, 0.0),
                    Some(1) => (0.86, -0.5),
                    Some(2) => (1.0, -1.0),
                    Some(3) => (0.91, -0.5),
                    _ => (1.0, 0.0),
                }
            } else {
                (1.0, 0.0)
            };
            let alpha = ((style.color >> 24) as f32 * opacity).round() as u32;
            paint.set_anti_alias(true);
            paint.set_color(color_argb((style.color & 0x00ffffff) | (alpha << 24)));
            let baseline = baseline + shift;
            let font = TextPaintStyle {
                face: if style.bold {
                    TextFace::BoldBody
                } else {
                    TextFace::Ui
                },
                italic: style.italic,
                shadow_offset: if style.obfuscated { size * 0.08 } else { 0.0 },
                measure_tail: true,
            };
            // 用实际字体宽度连接不同颜色和格式的片段。
            let end = self.draw_text(canvas, &run.text, (x, baseline), size, font, paint);
            let run_width = end.min(right) - x;
            let thickness = (size / 16.0).max(1.0);
            if run_width > 0.0 {
                if style.underline {
                    canvas.draw_rect(
                        Rect::from_xywh(x, baseline + size * 0.08, run_width, thickness),
                        paint,
                    );
                }
                if style.strikethrough {
                    canvas.draw_rect(
                        Rect::from_xywh(x, baseline - size * 0.28, run_width, thickness),
                        paint,
                    );
                }
            }
            x = end;
        }
    }
}

fn paint_glyph_run(
    canvas: &Canvas,
    text: &str,
    (x, y): (f32, f32),
    font: &Font,
    paint: &Paint,
    shadow_offset: f32,
) {
    if shadow_offset > 0.0 {
        canvas.draw_str(text, (x - shadow_offset, y), font, paint);
        canvas.draw_str(text, (x + shadow_offset, y), font, paint);
    }
    canvas.draw_str(text, (x, y), font, paint);
}

fn color_argb(argb: u32) -> Color {
    let [alpha, red, green, blue] = argb.to_be_bytes();
    Color::from_argb(alpha, red, green, blue)
}

/// 普通线条和九宫矩阵共用设备像素边界，平移和嵌套缩放都计入取整。
fn snap_edges<const N: usize>(
    transform: &Matrix,
    x: [f32; N],
    y: [f32; N],
) -> ([f32; N], [f32; N]) {
    if !transform.is_scale_translate() || transform.scale_x() <= 0.0 || transform.scale_y() <= 0.0 {
        return (x, y);
    }
    let snap = |edges: [f32; N], scale: f32, offset: f32| {
        edges.map(|edge| ((edge * scale + offset).round() - offset) / scale)
    };
    (
        snap(x, transform.scale_x(), transform.translate_x()),
        snap(y, transform.scale_y(), transform.translate_y()),
    )
}
