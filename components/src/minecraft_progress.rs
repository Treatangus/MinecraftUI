//! 进度条的数值绑定、语义配色和加载动画。

use std::{cell::Cell, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::ore_ui::{Bevel, inset, interpolate, label, paint_matrix, rect};
use crate::oreui_colors::{
    BACKGROUND, BORDER_STRONG, ERROR, ERROR_ACTIVE, INK, PRIMARY, PRIMARY_HOVER, TEXT, TEXT_MUTED,
};

const HEADER_HEIGHT: f32 = 23.0;
const MINIMAL_EDGE: f32 = 2.0;
const MINIMAL_GAP: f32 = 2.0;
const WHITE: u32 = 0xffffffff;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftProgressVariant {
    #[default]
    Normal,
    Success,
    Error,
}

/// 进度条轨道和填充的绘制样式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftProgressStyle {
    /// 带矩阵内框、立体填充和加载条纹。
    #[default]
    Matrix,
    /// 白色细边框和单色填充，加载时整块移动。
    Minimal,
}

impl MinecraftProgressStyle {
    fn track_height(self) -> f32 {
        match self {
            Self::Matrix => 22.0,
            Self::Minimal => 19.0,
        }
    }
}

/// 显示确定进度或总量未知的加载状态。
#[derive(Clone)]
pub struct MinecraftProgress {
    value: Binding<f32>,
    max: f32,
    label: Binding<String>,
    show_value: bool,
    indeterminate: Binding<bool>,
    variant: MinecraftProgressVariant,
    style: MinecraftProgressStyle,
    color: Option<u32>,
}

impl Default for MinecraftProgress {
    fn default() -> Self {
        Self {
            value: 0.0.into(),
            max: 100.0,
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
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置响应式进度值。实际显示限制在零到最大值之间。
    pub fn value(mut self, value: impl Into<Binding<f32>>) -> Self {
        self.value = value.into();
        self
    }

    /// 设置最大值，无效或非正数使用 100。
    pub fn max(mut self, max: f32) -> Self {
        self.max = if max.is_finite() && max > 0.0 {
            max
        } else {
            100.0
        };
        self
    }

    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    pub fn show_value(mut self, show_value: bool) -> Self {
        self.show_value = show_value;
        self
    }

    pub fn indeterminate(mut self, indeterminate: impl Into<Binding<bool>>) -> Self {
        self.indeterminate = indeterminate.into();
        self
    }

    pub fn variant(mut self, variant: MinecraftProgressVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn style(mut self, style: MinecraftProgressStyle) -> Self {
        self.style = style;
        self
    }

    /// 提供覆盖语义配色的 ARGB 颜色。
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    fn fraction(&self) -> f32 {
        let value = self.value.get();
        if value.is_nan() {
            return 0.0;
        }
        (value / self.max).clamp(0.0, 1.0)
    }

    fn colors(&self) -> (u32, u32) {
        if let Some(color) = self.color {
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

#[derive(Clone, Copy)]
struct ProgressMotion {
    from: f32,
    target: f32,
    since: u64,
    now: u64,
}

impl ProgressMotion {
    fn sample(self, time: u64) -> f32 {
        let progress = (time.saturating_sub(self.since) as f32 / 160.0).min(1.0);
        interpolate(self.from, self.target, progress)
    }
}

impl Component for MinecraftProgress {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let motion = cx
            .state(|| Rc::new(Cell::new(None::<ProgressMotion>)))
            .clone();
        let props = self.clone();
        Element::new(ProgressPaint {
            props: self.clone(),
            motion: motion.clone(),
        })
        .with_animation(move |now| {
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

struct ProgressPaint {
    props: MinecraftProgress,
    motion: Rc<Cell<Option<ProgressMotion>>>,
}

impl ProgressPaint {
    fn has_header(&self) -> bool {
        self.props.show_value || !self.props.label.get().is_empty()
    }
}

impl ElementExt for ProgressPaint {
    fn height(&self) -> f32 {
        let header = if self.has_header() {
            HEADER_HEIGHT
        } else {
            0.0
        };
        self.props.style.track_height() + header
    }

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
        let value_width = if self.props.show_value { 45.0 } else { 0.0 };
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
            let value = if indeterminate {
                "...".to_owned()
            } else {
                format!("{:.0}%", fraction * 100.0)
            };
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
        let track = Bounds {
            y: bounds.y + header,
            height: (bounds.height - header).clamp(0.0, self.props.style.track_height()),
            ..bounds
        };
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
                inset(track, 5.0)
            }
            MinecraftProgressStyle::Minimal => {
                rect(out, track.x, track.y, track.width, track.height, WHITE);
                let groove = inset(track, MINIMAL_EDGE);
                rect(out, groove.x, groove.y, groove.width, groove.height, INK);
                inset(groove, MINIMAL_GAP)
            }
        };
        if inner.width == 0.0 || inner.height == 0.0 {
            return;
        }
        let frame = self.motion.get();
        let shown = frame.map_or(fraction, |current| current.sample(current.now));
        let (offset, width) = if indeterminate {
            let phase = (frame.map_or(0, |current| current.now) % 1100) as f32 / 1100.0;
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

fn paint_matrix_fill(out: &mut Vec<Command>, bar: Bounds, fill: u32, shadow: u32, loading: bool) {
    let depth = 4.0_f32.min(bar.height);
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
        // 双色条纹与进度块一起移动，轨道裁剪限制两端溢出。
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
