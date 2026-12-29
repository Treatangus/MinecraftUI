/*! 以原生矩阵绘制加载环。 */

use std::{cell::Cell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::ore_ui::rect;

/** 旋转指示器的像素网格尺寸。 */
const GRID: usize = 9;
/** 指示器每一步动画持续的毫秒数。 */
const FRAME_MS: u64 = 60;
/** 点亮圆弧覆盖的格数。 */
const ARC_LENGTH: usize = 9;
/** 圆弧起始位置对应的格子。 */
const FIRST_CELL: usize = 13;
/** 弧线每帧沿这些像素坐标顺时针移动一格，外圈保留透明边距。 */
const RING: [(usize, usize); 16] = [
    (3, 1),
    (4, 1),
    (5, 1),
    (6, 2),
    (7, 3),
    (7, 4),
    (7, 5),
    (6, 6),
    (5, 7),
    (4, 7),
    (3, 7),
    (2, 6),
    (1, 5),
    (1, 4),
    (1, 3),
    (2, 2),
];

/** 旋转指示器的前景色。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSpinnerColor {
    /** 白色。 */
    #[default]
    White,
    /** 黑色。 */
    Black,
    /** 调用方指定的颜色。 */
    Custom(/** 直接颜色值或主题颜色引用。 */ crate::Color),
}
impl From<crate::Color> for MinecraftSpinnerColor {
    /** 将输入转换为 MinecraftSpinnerColor，保留原值的类型语义。 */
    fn from(color: crate::Color) -> Self {
        Self::Custom(color)
    }
}
impl From<u32> for MinecraftSpinnerColor {
    /** 将输入转换为 MinecraftSpinnerColor，保留原值的类型语义。 */
    fn from(color: u32) -> Self {
        Self::Custom(color.into())
    }
}
impl From<crate::ThemeColor> for MinecraftSpinnerColor {
    /** 将输入转换为 MinecraftSpinnerColor，保留原值的类型语义。 */
    fn from(color: crate::ThemeColor) -> Self {
        Self::Custom(color.into())
    }
}

/** 加载指示器，支持预设、主题色和自定义颜色。 */
pub struct MinecraftSpinner {
    /** 旋转动画的速度配置。 */
    speed: f32,
    /** 圆形指示器的逻辑直径。 */
    diameter: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: MinecraftSpinnerColor,
    /** 是否启用视觉过渡。 */
    animated: Binding<bool>,
}

impl Default for MinecraftSpinner {
    /** 返回加载指示器的默认配置。 */
    fn default() -> Self {
        Self {
            speed: 1.,
            diameter: 48.0,
            color: MinecraftSpinnerColor::White,
            animated: true.into(),
        }
    }
}

impl MinecraftSpinner {
    /** 创建加载指示器。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 修改像素环的逻辑直径。绘制时进一步受布局空间限制。 */
    pub fn diameter(mut self, diameter: f32) -> Self {
        if diameter.is_finite() && diameter > 0.0 {
            self.diameter = diameter;
        }
        self
    }

    /** 设置旋转指示器的动画速度。 */
    pub fn speed(mut self, speed: f32) -> Self {
        if speed.is_finite() && speed > 0. {
            self.speed = speed;
        }
        self
    }

    /** 设置控件的颜色。 */
    pub fn color(mut self, color: impl Into<MinecraftSpinnerColor>) -> Self {
        self.color = color.into();
        self
    }

    /** 控制装饰动画，不改变值更新逻辑。 */
    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }
}

impl Component for MinecraftSpinner {
    /** 将加载指示器的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let motion = context.state(|| Rc::new(SpinnerMotion::default())).clone();
        let animated = self.animated.clone();
        let settings = context.interaction_settings();
        let speed = self.speed;
        let color = match self.color {
            MinecraftSpinnerColor::White => 0xffffffff,
            MinecraftSpinnerColor::Black => 0xff000000,
            MinecraftSpinnerColor::Custom(c) => c.resolve(
                context
                    .inherited::<crate::oreui_theme::MinecraftTheme>()
                    .as_deref()
                    .unwrap_or(&crate::oreui_theme::ORE_COLORS),
            ),
        };
        Element::new(SpinnerPaint {
            motion: motion.clone(),
            diameter: self.diameter,
            color,
        })
        .with_timed_animation(move |now| {
            if !settings.animations_enabled || settings.animation_scale <= 0. || !animated.get() {
                motion.started_at.set(None);
                motion.phase.set(0);
                return None;
            }
            let start = motion.started_at.get().unwrap_or_else(|| {
                motion.started_at.set(Some(now));
                now
            });
            let period = ((FRAME_MS as f32) * settings.animation_scale / speed)
                .round()
                .max(1.) as u64;
            let elapsed = now.saturating_sub(start);
            motion.phase.set((elapsed / period) % RING.len() as u64);
            Some(period - elapsed % period)
        })
    }
}

/** 保存旋转指示器的当前动画相位。 */
#[derive(Default)]
struct SpinnerMotion {
    /** 记录开始时刻的毫秒时间戳。 */
    started_at: Cell<Option<u64>>,
    /** 用于确定当前帧外观的动画相位。 */
    phase: Cell<u64>,
}

/** 根据相位和颜色绘制旋转指示器。 */
struct SpinnerPaint {
    /** 在相邻帧之间保留的运动状态。 */
    motion: Rc<SpinnerMotion>,
    /** 圆形指示器的逻辑直径。 */
    diameter: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
}

impl ElementExt for SpinnerPaint {
    /** 按旋转指示器直径预留空间。 */
    fn height(&self) -> f32 {
        self.diameter
    }

    /** 绘制当前动画相位的像素圆弧。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let area = padding.unwrap_or_default().apply(bounds);
        let diameter = self.diameter.min(area.width).min(area.height);
        if diameter <= 0.0 {
            return;
        }
        paint_spinner(
            out,
            area.x + (area.width - diameter) * 0.5,
            area.y + (area.height - diameter) * 0.5,
            diameter,
            self.motion.phase.get(),
            self.color,
        );
    }
}

/** 根据时间计算当前旋转动画的相位。 */
pub(crate) fn spinner_phase(now_ms: u64) -> u64 {
    (now_ms / FRAME_MS) % RING.len() as u64
}

/** 把当前相位的像素圆弧绘制到指定区域。 */
pub(crate) fn paint_spinner(
    out: &mut Vec<Command>,
    x: f32,
    y: f32,
    size: f32,
    phase: u64,
    color: u32,
) {
    let cell = size / GRID as f32;
    let start = phase as usize + FIRST_CELL;
    let mut rows = [0_u16; GRID];
    for step in 0..ARC_LENGTH {
        let (column, row) = RING[(start + step) % RING.len()];
        rows[row] |= 1 << column;
    }
    for (row, mut pixels) in rows.into_iter().enumerate() {
        while pixels != 0 {
            /* 合并同行相邻的像素，保持原帧轮廓并减少绘制命令。 */
            let first = pixels.trailing_zeros();
            let run = (pixels >> first).trailing_ones();
            rect(
                out,
                x + first as f32 * cell,
                y + row as f32 * cell,
                run as f32 * cell,
                cell,
                color,
            );
            pixels &= !(((1 << run) - 1) << first);
        }
    }
}
