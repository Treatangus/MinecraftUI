//! 以原生矩阵绘制加载环。

use std::{cell::Cell, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::ore_ui::rect;

const GRID: usize = 9;
const FRAME_MS: u64 = 60;
const ARC_LENGTH: usize = 9;
const FIRST_CELL: usize = 13;
// 外侧一圈透明留白。弧线每帧沿这 16 个像素位置顺时针移动一格。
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSpinnerColor {
    #[default]
    White,
    Black,
}

/// 加载指示器，支持纯白色和纯黑色预设。
pub struct MinecraftSpinner {
    diameter: f32,
    color: MinecraftSpinnerColor,
    animated: Binding<bool>,
}

impl Default for MinecraftSpinner {
    fn default() -> Self {
        Self {
            diameter: 48.0,
            color: MinecraftSpinnerColor::White,
            animated: true.into(),
        }
    }
}

impl MinecraftSpinner {
    pub fn new() -> Self {
        Self::default()
    }

    /// 修改像素环的逻辑直径。绘制时进一步受布局空间限制。
    pub fn diameter(mut self, diameter: f32) -> Self {
        if diameter.is_finite() && diameter > 0.0 {
            self.diameter = diameter;
        }
        self
    }

    pub fn color(mut self, color: MinecraftSpinnerColor) -> Self {
        self.color = color;
        self
    }

    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }
}

impl Component for MinecraftSpinner {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let motion = cx.state(|| Rc::new(SpinnerMotion::default())).clone();
        let animated = self.animated.clone();
        let color = match self.color {
            MinecraftSpinnerColor::White => 0xffffffff,
            MinecraftSpinnerColor::Black => 0xff000000,
        };
        Element::new(SpinnerPaint {
            motion: motion.clone(),
            diameter: self.diameter,
            color,
        })
        .with_animation(move |now| {
            if !animated.get() {
                motion.started_at.set(None);
                return false;
            }
            let start = motion.started_at.get().unwrap_or_else(|| {
                motion.started_at.set(Some(now));
                now
            });
            motion.phase.set(spinner_phase(now.saturating_sub(start)));
            true
        })
    }
}

#[derive(Default)]
struct SpinnerMotion {
    started_at: Cell<Option<u64>>,
    phase: Cell<u64>,
}

struct SpinnerPaint {
    motion: Rc<SpinnerMotion>,
    diameter: f32,
    color: u32,
}

impl ElementExt for SpinnerPaint {
    fn height(&self) -> f32 {
        self.diameter
    }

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

pub(crate) fn spinner_phase(now_ms: u64) -> u64 {
    (now_ms / FRAME_MS) % RING.len() as u64
}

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
            // 合并同行相邻的像素，保持原帧轮廓并减少绘制命令。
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
