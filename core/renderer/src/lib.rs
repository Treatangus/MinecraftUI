/*! Skia 栅格和 Vulkan 命令执行器。 */
/** 图片资源驻留与预算。 */
mod cache;
use cache::ImageCache;
pub use cache::{RenderCacheBudget, RenderCacheStats};
/** 按帧记录绘制阶段耗时。 */
#[cfg(feature = "inspector")]
mod diagnostics;
#[cfg(feature = "inspector")]
pub use diagnostics::RenderStage;
/** 后端选择、帧目标和绘制报告。 */
mod execution;
/** Vulkan 设备、离屏绘制和原生窗口交换链。 */
mod vulkan;
use execution::{Execution, FrameTarget};
pub use execution::{
    GpuError, PresentationMode, RenderError, RenderMode, RenderPath, RenderReport,
};
#[cfg(any(windows, target_os = "android"))]
pub use vulkan::swapchain::{PresentError, Swapchain};
/** 内置图标的路径与绘制。 */
mod icons;
/** PNG 解码与图像变换。 */
mod images;
/** 将运行时位图绘制到画布。 */
mod raster_images;
/** 保留像素、上一帧命令及失效区域。 */
mod retained;
/** 字体选择、段落布局和文字绘制。 */
mod text;
/** 像素纹理与九宫格绘制。 */
mod texture;

pub use images::decode_png_texture;
pub use retained::{DamageAreas, DamageRect, FrameUpdate, RetainedFrame};
pub use text::text_metrics;

use std::sync::Once;

use minecraftui_runtime::{Bounds, Command, FormattedTextRun, LabelAlign};
use skia_safe::{Canvas, Color, Font, Matrix, Paint, PaintStyle, RRect, Rect, Typeface, graphics};
use text::{TextFace, with_engine};

/** 单个 RGBA 帧缓冲允许申请的最大字节数。 */
pub const MAX_FRAME_BYTES: usize = 256 * 1024 * 1024;

/** 随应用分发的 Noto 字体许可原文。 */
pub const NOTO_LICENSE: &str = include_str!("../../../assets/licenses/OFL.txt");
/** 随应用分发的图标资源许可原文。 */
pub const MCUI_ICON_LICENSE: &str = include_str!("../../../assets/licenses/mcui-icons-MIT.txt");

/** Skia 全局字形缓存的默认字节上限。 */
const MAX_GLYPH_CACHE_BYTES: usize = 16 * 1024 * 1024;
/** 多个渲染器共用进程级字形缓存，仅首次创建时调整上限。 */
static GLYPH_CACHE_BUDGET: Once = Once::new();

/** 一次文本绘制采用的字体选择、倾斜和阴影配置。 */
#[derive(Clone, Copy)]
struct TextPaintStyle {
    /** 选择固定界面字形或按字号匹配。 */
    face: TextFace,
    /** 是否在绘制时倾斜字形。 */
    italic: bool,
    /** 阴影相对原始基线的偏移量。 */
    shadow_offset: f32,
    /** 是否为后续文本保留当前片段的推进量。 */
    measure_tail: bool,
}

impl TextPaintStyle {
    /** 创建无倾斜和阴影的普通文字配置。 */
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

    /** 按目标字号和样式配置字体并应用粗体或斜体。 */
    fn font(self, face: Typeface, size: f32) -> Font {
        let mut font = Font::new(face, size);
        font.set_embolden(matches!(self.face, TextFace::BoldBody));
        if self.italic {
            font.set_skew_x(-0.25);
        }
        font
    }
}

/** 执行核心绘制命令的 Skia 渲染器。设备状态和图像预算由实例独立持有。 */
pub struct Renderer {
    /** 当前窗口的执行策略、设备与最近一次结果。 */
    execution: Execution,
    /** 开发构建中可选的单帧计时。 */
    #[cfg(feature = "inspector")]
    trace: Option<diagnostics::Trace>,
    /** 与当前渲染器同寿命的图像和路径缓存。 */
    cache: ImageCache,
}

impl Default for Renderer {
    /** 按默认策略构造独立渲染器。 */
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    /** 创建图像缓存并配置全局字形预算，首次绘制时按需打开设备。 */
    pub fn new() -> Self {
        GLYPH_CACHE_BUDGET.call_once(|| {
            if graphics::font_cache_limit() > MAX_GLYPH_CACHE_BYTES {
                graphics::set_font_cache_limit(MAX_GLYPH_CACHE_BYTES);
            }
        });
        Self {
            execution: Execution::default(),
            #[cfg(feature = "inspector")]
            trace: None,
            cache: ImageCache::default(),
        }
    }

    /** 在内存压力下回收可重新生成的绘制资源。 */
    pub fn trim(&mut self) {
        if let Some(device) = self.execution.device.as_mut() {
            device.trim();
        }
        text::trim();
        self.cache.clear();
        graphics::purge_font_cache();
    }

    /** 绘制到 sRGB 的 RGBA8 表面，输出底色全不透明。 */
    pub fn draw(
        &mut self,
        list: &[Command],
        pixels: &mut [u8],
        width: usize,
        height: usize,
        row_bytes: usize,
        scale: f32,
    ) -> bool {
        self.try_draw(list, pixels, width, height, row_bytes, scale)
            .is_ok()
    }

    /** GPU 表面可跨帧保留，最外层保存点保护上一帧之外的坐标和裁剪状态。 */
    fn paint_commands(
        &mut self,
        list: &[Command],
        canvas: &Canvas,
        scale: f32,
        update: FrameUpdate,
    ) {
        let initial = canvas.save();
        /* 在设备坐标下限定清屏与重绘范围，再应用窗口和应用自身的缩放。 */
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
        if let FrameUpdate::Regions(areas) = update {
            let rects: Vec<_> = areas
                .as_slice()
                .iter()
                .map(|rect| {
                    skia_safe::IRect::new(
                        rect.left as i32,
                        rect.top as i32,
                        rect.right as i32,
                        rect.bottom as i32,
                    )
                })
                .collect();
            let mut clip = skia_safe::Region::new();
            clip.set_rects(&rects);
            canvas.clip_region(&clip, None);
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
                Command::PushMirrorX { center_x } => {
                    canvas.save();
                    let offset = center_x * 2.;
                    if offset.is_finite() {
                        canvas.translate((offset, 0.));
                        canvas.scale((-1., 1.));
                        transform = canvas.local_to_device_as_3x3();
                    }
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
                    /* 相邻矩阵单元共用像素边界，避免非整数缩放时出现缝隙。 */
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
                    .cache
                    .draw_path(canvas, *bounds, *view_size, path, *color),
                Command::IconPixels {
                    bounds,
                    view_box,
                    path,
                    pixel_size,
                    color,
                } => self
                    .cache
                    .draw_pixels(canvas, *bounds, *view_box, path, *pixel_size, *color),
                Command::IconPng { bounds, png } => self.cache.draw_png(canvas, *bounds, png),
                Command::PngImage {
                    bounds,
                    png,
                    fallback_commands,
                } => {
                    if self.cache.draw_cover(canvas, *bounds, png) && *fallback_commands > 0 {
                        let _ = commands.nth(*fallback_commands - 1);
                    }
                }
                Command::Image {
                    bounds,
                    source,
                    image,
                    linear,
                    tint,
                } => {
                    self.cache
                        .draw_image(canvas, *bounds, *source, image, *linear, *tint);
                }
                Command::TexturedQuads { texture, quads } => {
                    self.cache.draw_texture(canvas, texture, quads);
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
                    Self::draw_text(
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
                    weight,
                } => {
                    paint.set_anti_alias(true);
                    paint.set_color(color_argb(*color));
                    with_engine(|engine| {
                        engine.label(text, *size, bounds.width).draw_weighted(
                            canvas,
                            *bounds,
                            *size,
                            *align,
                            &paint,
                            *weight == minecraftui_runtime::FontWeight::Bold,
                        );
                    });
                }
                Command::Paragraph { bounds, block } => {
                    text::draw_paragraph(canvas, *bounds, block)
                }
                Command::FormattedText {
                    x,
                    baseline,
                    width,
                    size,
                    runs,
                    obfuscation_phase,
                } if width.is_finite() && *width > 0.0 && size.is_finite() && *size > 0.0 => {
                    Self::draw_formatted_text(
                        canvas,
                        runs,
                        (*x, *baseline),
                        (*width, *size),
                        *obfuscation_phase,
                        &mut paint,
                    );
                }
                _ => {}
            }
        }
        canvas.restore_to_count(initial);
    }

    /** 在当前画布上绘制带字形回退和可选阴影的文字。 */
    fn draw_text(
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

    /** 在统一基线上排列已解析样式的片段并处理混淆效果。 */
    fn draw_formatted_text(
        canvas: &Canvas,
        runs: &[FormattedTextRun],
        (mut x, baseline): (f32, f32),
        (width, size): (f32, f32),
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
            /* 用实际字体宽度连接不同颜色和格式的片段。 */
            let end = Self::draw_text(canvas, &run.text, (x, baseline), size, font, paint);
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

/** 按统一基线绘制一段已经选好字体的文字。 */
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

/** 把命令中的 ARGB 整数转换为 Skia 颜色。 */
fn color_argb(argb: u32) -> Color {
    let [alpha, red, green, blue] = argb.to_be_bytes();
    Color::from_argb(alpha, red, green, blue)
}

/** 普通线条和九宫矩阵共用设备像素边界，平移和嵌套缩放都计入取整。 */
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
