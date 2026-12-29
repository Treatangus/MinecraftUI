/*! 进度条的数值绑定、语义配色和加载动画。 */

use std::{cell::Cell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::ore_ui::{Bevel, inset, interpolate, label, paint_matrix, rect};
use crate::oreui_colors::{
    BACKGROUND, BORDER_STRONG, ERROR, ERROR_ACTIVE, INK, PRIMARY, PRIMARY_HOVER, TEXT, TEXT_MUTED,
};

/** 进度标题区域的高度。 */
const HEADER_HEIGHT: f32 = 23.0;
/** 简洁进度条的边缘宽度。 */
const MINIMAL_EDGE: f32 = 2.0;
/** 简洁进度条各部分之间的间隔。 */
const MINIMAL_GAP: f32 = 2.0;
/** 进度条高光使用的白色。 */
const WHITE: u32 = 0xffffffff;

/** 进度条的结果状态。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftProgressVariant {
    /** 显示常规任务进度。 */
    #[default]
    Normal,
    /** 成功提示。 */
    Success,
    /** 错误提示。 */
    Error,
}

/** 进度条轨道和填充的绘制样式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftProgressStyle {
    /** 带矩阵内框、立体填充和加载条纹。 */
    #[default]
    Matrix,
    /** 白色细边框和单色填充，加载时整块移动。 */
    Minimal,
}

impl MinecraftProgressStyle {
    /** 返回当前进度样式的默认轨道高度。 */
    fn track_height(self) -> f32 {
        match self {
            Self::Matrix => 22.0,
            Self::Minimal => 19.0,
        }
    }
}

/** 显示确定进度或总量未知的加载状态。 */
#[derive(Clone)]
pub struct MinecraftProgress {
    /** 外部传入的当前进度。 */
    value: Binding<f32>,
    /** 允许的最小值。 */
    min: f32,
    /** 允许的最大值。 */
    max: f32,
    /** 轨道或边缘的逻辑厚度。 */
    thickness: Option<f32>,
    /** 是否启用视觉过渡。 */
    animated: Binding<bool>,
    /** 将进度值转换为显示文字的格式化函数。 */
    formatter: Option<Rc<dyn Fn(f32) -> String>>,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 是否显示当前数值。 */
    show_value: bool,
    /** 是否处于未确定进度状态。 */
    indeterminate: Binding<bool>,
    /** 当前选用的外观预设。 */
    variant: MinecraftProgressVariant,
    /** 当前使用的样式。 */
    style: MinecraftProgressStyle,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<crate::Color>,
}

impl Default for MinecraftProgress {
    /** 返回进度条的默认配置。 */
    fn default() -> Self {
        Self {
            value: 0.0.into(),
            min: 0.0,
            max: 100.0,
            thickness: None,
            animated: true.into(),
            formatter: None,
            label: "".into(),
            show_value: true,
            indeterminate: false.into(),
            variant: MinecraftProgressVariant::Normal,
            style: MinecraftProgressStyle::default(),
            color: None,
        }
    }
}

impl MinecraftProgress {
    /** 创建进度条。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置响应式进度值。实际显示限制在设定范围之内。 */
    pub fn value(mut self, value: impl Into<Binding<f32>>) -> Self {
        self.value = value.into();
        self
    }

    /** 设置数值范围。反向端点会归一化，非有限值和空区间被忽略。 */
    pub fn range(mut self, range: std::ops::RangeInclusive<f32>) -> Self {
        let (a, b) = range.into_inner();
        if a.is_finite() && b.is_finite() && a != b && (a - b).is_finite() {
            self.min = a.min(b);
            self.max = a.max(b);
        }
        self
    }
    /** 设置轨道的逻辑高度。 */
    pub fn track_height(mut self, thickness: f32) -> Self {
        if thickness.is_finite() && thickness > 0. {
            self.thickness = Some(thickness);
        }
        self
    }
    /** 控制装饰动画，不改变值更新逻辑。 */
    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }
    /** 将已限制到范围内的实际数值格式化为读数。 */
    pub fn value_format(mut self, formatter: impl Fn(f32) -> String + 'static) -> Self {
        self.formatter = Some(Rc::new(formatter));
        self
    }
    /** 解析显式轨道厚度和样式默认值。 */
    fn thickness(&self) -> f32 {
        self.thickness.unwrap_or_else(|| self.style.track_height())
    }

    /** 设置最大值，忽略无效上界。 */
    pub fn max(mut self, max: f32) -> Self {
        if max.is_finite() && max > self.min && (max - self.min).is_finite() {
            self.max = max;
        }
        self
    }

    /** 设置进度说明文字。 */
    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    /** 控制是否展示当前数值。 */
    pub fn show_value(mut self, show_value: bool) -> Self {
        self.show_value = show_value;
        self
    }

    /** 以未知进度方式展示正在进行的任务。 */
    pub fn indeterminate(mut self, indeterminate: impl Into<Binding<bool>>) -> Self {
        self.indeterminate = indeterminate.into();
        self
    }

    /** 选择进度指示器的显示形态。 */
    pub fn variant(mut self, variant: MinecraftProgressVariant) -> Self {
        self.variant = variant;
        self
    }

    /** 选择外观预设。 */
    pub fn style(mut self, style: MinecraftProgressStyle) -> Self {
        self.style = style;
        self
    }

    /** 提供覆盖语义配色的 ARGB 颜色。 */
    pub fn color(mut self, color: impl Into<crate::Color>) -> Self {
        self.color = Some(color.into());
        self
    }

    /** 将当前进度换算为有效填充比例。 */
    fn fraction(&self) -> f32 {
        let value = self.value.get();
        if value.is_nan() {
            return 0.0;
        }
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    /** 解析当前变体所需的主题颜色。 */
    fn colors(&self) -> (u32, u32) {
        if let Some(crate::Color::Argb(color)) = self.color {
            let dark = |shift: u32| (((color >> shift) & 0xff) * 7 / 10) << shift;
            return (color, (color & 0xff000000) | dark(16) | dark(8) | dark(0));
        }
        match self.variant {
            MinecraftProgressVariant::Normal if self.style == MinecraftProgressStyle::Minimal => {
                (WHITE, WHITE)
            }
            MinecraftProgressVariant::Normal | MinecraftProgressVariant::Success => {
                (PRIMARY, PRIMARY_HOVER)
            }
            MinecraftProgressVariant::Error => (ERROR, ERROR_ACTIVE),
        }
    }
}

/** 进度变化和不确定进度的动画状态。 */
#[derive(Clone, Copy)]
struct ProgressMotion {
    /** 过渡开始时的位置。 */
    from: f32,
    /** 需要到达的目标位置。 */
    target: f32,
    /** 当前过渡阶段的起始时间。 */
    since: u64,
    /** 最近一次更新时的毫秒时间戳。 */
    now: u64,
}

impl ProgressMotion {
    /** 按时间采样进度过渡。 */
    fn sample(self, time: u64) -> f32 {
        let progress = (time.saturating_sub(self.since) as f32 / 160.0).min(1.0);
        interpolate(self.from, self.target, progress)
    }
}

impl Component for MinecraftProgress {
    /** 将进度条的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let motion = context
            .state(|| Rc::new(Cell::new(None::<ProgressMotion>)))
            .clone();
        let settings = context.interaction_settings();
        let mut props = self.clone();
        if let Some(color) = self.color {
            let theme = context.inherited::<crate::oreui_theme::MinecraftTheme>();
            props.color = Some(crate::Color::Argb(
                color.resolve(theme.as_deref().unwrap_or(&crate::oreui_theme::ORE_COLORS)),
            ));
        }
        let animate =
            settings.animations_enabled && settings.animation_scale > 0. && self.animated.get();
        if !animate {
            motion.set(None);
        }
        let element = Element::new(ProgressPaint {
            props: props.clone(),
            motion: motion.clone(),
        });
        if !animate {
            return element;
        }
        element.with_animation(move |now| {
            let now = (now as f64 / settings.animation_scale as f64) as u64;
            let target = props.fraction();
            let mut frame = motion.get().unwrap_or(ProgressMotion {
                from: target,
                target,
                since: now,
                now,
            });
            if target != frame.target {
                frame.from = frame.sample(now);
                frame.target = target;
                frame.since = now;
            }
            frame.now = now;
            motion.set(Some(frame));
            props.indeterminate.get() || frame.sample(now) != target
        })
    }
}

/** 按当前进度绘制轨道与填充区域。 */
struct ProgressPaint {
    /** 此次挂载所使用的控件声明。 */
    props: MinecraftProgress,
    /** 在相邻帧之间保留的运动状态。 */
    motion: Rc<Cell<Option<ProgressMotion>>>,
}

impl ProgressPaint {
    /** 判断是否需要为说明和数值留出标题区域。 */
    fn has_header(&self) -> bool {
        self.props.show_value || !self.props.label.get().is_empty()
    }
}

impl ElementExt for ProgressPaint {
    /** 按标题是否可见计算进度指示器所需高度。 */
    fn height(&self) -> f32 {
        let header = if self.has_header() {
            HEADER_HEIGHT
        } else {
            0.0
        };
        self.props.thickness() + header
    }

    /** 绘制进度标题、轨道及当前填充部分。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let indeterminate = self.props.indeterminate.get();
        let fraction = self.props.fraction();
        let header = if self.has_header() {
            HEADER_HEIGHT
        } else {
            0.0
        };
        let text = self.props.label.get();
        let value = if !self.props.show_value {
            String::new()
        } else if indeterminate {
            "...".to_owned()
        } else if let Some(format) = &self.props.formatter {
            format(self.props.min + (self.props.max - self.props.min) * fraction)
        } else {
            format!("{:.0}%", fraction * 100.)
        };
        let value_width = if self.props.show_value {
            (value.chars().map(crate::ore_ui::estimate).sum::<f32>() * 14. + 8.)
                .max(45.)
                .min(bounds.width)
        } else {
            0.
        };
        if header > 0.0 {
            label(
                out,
                &text,
                Bounds {
                    width: (bounds.width - value_width).max(0.0),
                    height: 17.0,
                    ..bounds
                },
                14.0,
                TEXT,
                false,
            );
        }
        if self.props.show_value {
            label(
                out,
                &value,
                Bounds {
                    x: bounds.x + (bounds.width - value_width).max(0.0),
                    width: value_width.min(bounds.width),
                    height: 17.0,
                    ..bounds
                },
                14.0,
                TEXT_MUTED,
                true,
            );
        }
        let available = (bounds.height - header).max(0.);
        if available <= 0. || bounds.width <= 0. {
            return;
        }
        let track = Bounds {
            y: bounds.y + header,
            height: available.min(self.props.thickness()),
            ..bounds
        };
        self.paint_track(out, track, indeterminate, fraction);
    }
}
impl ProgressPaint {
    /** 绘制轨道背景、已填充区域和当前位置。 */
    fn paint_track(
        &self,
        out: &mut Vec<Command>,
        track: Bounds,
        indeterminate: bool,
        fraction: f32,
    ) {
        let inner = match self.props.style {
            MinecraftProgressStyle::Matrix => {
                rect(
                    out,
                    track.x,
                    track.y,
                    track.width,
                    track.height,
                    BORDER_STRONG,
                );
                paint_matrix(
                    out,
                    inset(track, 2.0),
                    Bevel {
                        face: INK,
                        light: 0xff000000,
                        shade: BACKGROUND,
                    },
                );
                inset(track, 5.0_f32.min(track.height * 0.25))
            }
            MinecraftProgressStyle::Minimal => {
                rect(out, track.x, track.y, track.width, track.height, WHITE);
                let groove = inset(track, MINIMAL_EDGE.min(track.height * 0.18));
                rect(out, groove.x, groove.y, groove.width, groove.height, INK);
                inset(groove, MINIMAL_GAP.min(track.height * 0.12))
            }
        };
        if inner.width == 0.0 || inner.height == 0.0 {
            return;
        }
        let frame = self.motion.get();
        let shown = frame.map_or(fraction, |current| current.sample(current.now));
        let (offset, width) = if indeterminate {
            let phase = frame.map_or(0.5, |current| (current.now % 1100) as f32 / 1100.0);
            (
                inner.width * interpolate(-0.495, 1.035, phase),
                inner.width * 0.45,
            )
        } else {
            (0.0, inner.width * shown)
        };
        let bar = Bounds {
            x: inner.x + offset,
            width,
            ..inner
        };
        let (fill, shadow) = self.props.colors();
        out.push(Command::PushClip(inner));
        match self.props.style {
            MinecraftProgressStyle::Matrix => {
                paint_matrix_fill(out, bar, fill, shadow, indeterminate)
            }
            MinecraftProgressStyle::Minimal => rect(out, bar.x, bar.y, bar.width, bar.height, fill),
        }
        out.push(Command::PopClip);
    }
}

/** 在进度填充区绘制立体表面和底部阴影。 */
fn paint_matrix_fill(out: &mut Vec<Command>, bar: Bounds, fill: u32, shadow: u32, loading: bool) {
    let depth = 4.0_f32.min(bar.height * 0.33);
    paint_matrix(
        out,
        Bounds {
            height: bar.height - depth,
            ..bar
        },
        Bevel::highlighted(fill, 30, 12),
    );
    rect(
        out,
        bar.x,
        bar.y + bar.height - depth,
        bar.width,
        depth,
        shadow,
    );
    if loading {
        /* 双色条纹与进度块一起移动，轨道裁剪限制两端溢出。 */
        for stripe in 0..(bar.width / 24.0).ceil() as usize {
            let x = stripe as f32 * 24.0;
            rect(
                out,
                bar.x + x,
                bar.y,
                (bar.width - x).min(12.0),
                bar.height,
                0x33ffffff,
            );
        }
    }
}

/** 直接从构造器取值，防止文档按布尔类型猜测默认值。 */
#[cfg(test)]
#[test]
fn documented_default_animated() {
    let control = MinecraftProgress::new();
    crate::verify_default("MinecraftProgress.animated", control.animated.get());
    assert!(!control.animated(false).animated.get());
}

/** 验证进度范围归一化与静态绘制。 */
#[cfg(test)]
mod tests {
    use super::*;
    use minecraftui_runtime::{Layout, Node};
    /** 核对负起点与逆序端点的进度限制。 */
    #[test]
    fn clamped_range_accepts_negative_offset_and_reversed_endpoints() {
        let bar = MinecraftProgress::new().range(50.0..=-50.0).value(0.);
        assert_eq!(bar.fraction(), 0.5);
        assert_eq!(bar.clone().value(-80.).fraction(), 0.);
        assert_eq!(bar.value(90.).fraction(), 1.);
    }
    /** 检查静态指示器保持轨道高度且不持续申请帧。 */
    #[test]
    fn static_indicator_keeps_horizontal_track_height_and_no_frame_loop() {
        let bar = MinecraftProgress::new()
            .animated(false)
            .indeterminate(true)
            .track_height(8.)
            .show_value(false);
        let mut scene = Node::component("bar", Layout::default(), bar).mount();
        scene.layout(Bounds {
            x: 0.,
            y: 0.,
            width: 180.,
            height: 20.,
        });
        scene.tick(0);
        let mut out = vec![];
        scene.paint(&mut out);
        assert!(
            out.iter()
                .any(|c| matches!(c, Command::PushClip(b) if b.width > 160. && b.height <= 8.))
        );
        assert!(
            !out.iter()
                .any(|c| matches!(c, Command::PushRotation { .. }))
        );
        assert_eq!(scene.frame_delay(), None);
    }
}
