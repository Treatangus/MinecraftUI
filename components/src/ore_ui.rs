//! Ore UI 的矩阵绘制、配色和无状态辅助函数。

use minecraftui_core::{
    Bounds, Command, ComponentContext, Insets, Label, RectFrame, Sound, VisualState,
};

use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

pub(crate) use crate::oreui_colors::{
    DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK, TEXT,
};

// 开关与分段滑块使用同一套滑动和回摆节奏。
pub(crate) const SLIDE_MS: u64 = 125;
pub(crate) const SWAY_MS: u64 = 175;

/// 在提交和回调之前读取禁用状态，确保禁用控件不播放音效。
pub(crate) fn activation_sound(disabled: bool, cue: Sound) -> Option<Sound> {
    (!disabled).then_some(cue)
}

/// 按毫秒计算动画进度，完成后始终返回 1。
pub(crate) fn animation_progress(elapsed: u64, duration: u64) -> f32 {
    if elapsed >= duration {
        1.0
    } else {
        elapsed as f32 / duration as f32
    }
}

pub(crate) fn interpolate(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

pub(crate) fn rect(out: &mut Vec<Command>, x: f32, y: f32, width: f32, height: f32, color: u32) {
    if width > 0.0 && height > 0.0 {
        out.push(Command::Rect {
            x,
            y,
            width,
            height,
            color,
        });
    }
}

/// 外投影独立于边框和按压用的内斜面。等级 0 不产生绘制命令。
#[derive(Clone, Copy)]
pub(crate) struct Elevation {
    offset: f32,
    color: u32,
}

impl Elevation {
    pub(crate) fn new(level: u8, color: u32) -> Self {
        Self {
            offset: f32::from(level.min(24)),
            color,
        }
    }

    pub(crate) fn inherited(cx: &ComponentContext<'_>, level: u8) -> Self {
        let color = cx
            .inherited::<MinecraftTheme>()
            .map_or(ORE_COLORS.shadow, |theme| theme.shadow);
        Self::new(level, color)
    }

    pub(crate) fn dimmed(self) -> Self {
        self.with_opacity(77)
    }

    pub(crate) fn with_opacity(self, opacity: u8) -> Self {
        Self {
            color: (self.color & 0x00ffffff)
                | (((self.color >> 24) * u32::from(opacity) / 255) << 24),
            ..self
        }
    }

    pub(crate) fn paint(self, out: &mut Vec<Command>, bounds: Bounds) {
        if self.offset > 0.0 && self.color >> 24 != 0 {
            rect(
                out,
                bounds.x + self.offset,
                bounds.y + self.offset,
                bounds.width,
                bounds.height,
                self.color,
            );
        }
    }

    /// 头像只向下偏移阴影，圆角与头像边框一致。
    pub(crate) fn paint_below(self, out: &mut Vec<Command>, bounds: Bounds, radius: f32) {
        if self.offset > 0.0 && self.color >> 24 != 0 {
            out.push(Command::RoundedRect {
                bounds: Bounds {
                    y: bounds.y + self.offset,
                    ..bounds
                },
                radius,
                color: self.color,
                stroke: 0.0,
            });
        }
    }
}

pub(crate) fn inset(b: Bounds, amount: f32) -> Bounds {
    Bounds {
        x: b.x + amount,
        y: b.y + amount,
        width: (b.width - amount * 2.0).max(0.0),
        height: (b.height - amount * 2.0).max(0.0),
    }
}

pub(crate) struct Bevel {
    pub face: u32,
    pub light: u32,
    pub shade: u32,
}

impl Bevel {
    pub(crate) fn flat(color: u32) -> Self {
        Self {
            face: color,
            light: color,
            shade: color,
        }
    }

    pub(crate) fn highlighted(color: u32, light: u8, shade: u8) -> Self {
        Self {
            face: color,
            light: mix_with_white(color, light),
            shade: mix_with_white(color, shade),
        }
    }
}

fn mix_with_white(color: u32, percent: u8) -> u32 {
    // 按每个通道混合高光，面色仍使用原有配色。
    let weight = u32::from(percent);
    let channel = |shift: u32| -> u32 {
        let base = (color >> shift) & 0xff_u32;
        ((base * (100 - weight) + 255 * weight + 50) / 100) << shift
    };
    (color & 0xff000000) | channel(16) | channel(8) | channel(0)
}

pub(crate) fn paint_bevel(out: &mut Vec<Command>, bounds: Bounds, palette: Bevel) {
    paint_framed(out, bounds, palette, INK, (0.0, INK));
}

/// 使用同一套边框、斜面和底部阴影绘制不同控件。
pub(crate) fn paint_framed(
    out: &mut Vec<Command>,
    bounds: Bounds,
    palette: Bevel,
    border: u32,
    (depth, shadow): (f32, u32),
) {
    RectFrame::paint_framed(
        out,
        bounds,
        [palette.face, palette.light, palette.shade],
        border,
        (depth, shadow),
    );
}

pub(crate) fn paint_matrix(out: &mut Vec<Command>, bounds: Bounds, palette: Bevel) {
    RectFrame::paint_matrix(out, bounds, [palette.face, palette.light, palette.shade]);
}

pub(crate) fn paint_cells(out: &mut Vec<Command>, x: [f32; 4], y: [f32; 4], colors: [[u32; 3]; 3]) {
    out.push(Command::RectMatrix { x, y, colors });
}

pub(crate) fn paint_panel(out: &mut Vec<Command>, bounds: Bounds, theme: &MinecraftTheme) {
    // 面板只承载轨道。指针和焦点的反馈由滑块自己绘制。
    let palette = if theme.surface == ORE_COLORS.surface {
        Bevel {
            face: 0xff343637,
            light: 0xff646668,
            shade: 0xff2c2d2f,
        }
    } else {
        Bevel {
            face: theme.surface,
            light: mix_with_white(theme.surface, 23),
            shade: color_percent(theme.surface, 84),
        }
    };
    paint_framed(out, bounds, palette, theme.border, (0.0, 0));
}

pub(crate) fn paint_thumb(
    out: &mut Vec<Command>,
    bounds: Bounds,
    state: VisualState,
    theme: &MinecraftTheme,
) {
    let highlighted = state.focused || state.hovered;
    let palette = if theme.thumb != ORE_COLORS.thumb {
        // 自定义滑块的悬停、亮边和暗边都从同一个面色派生。
        if highlighted {
            Bevel::highlighted(color_percent(theme.thumb, 85), 80, 56)
        } else {
            Bevel::highlighted(theme.thumb, 60, 40)
        }
    } else if highlighted {
        Bevel {
            face: 0xffb1b2b5,
            light: 0xffefeff0,
            shade: 0xffdcdddf,
        }
    } else {
        Bevel {
            face: theme.thumb,
            light: 0xffececee,
            shade: 0xffe3e3e5,
        }
    };
    let shadow = if theme.thumb == ORE_COLORS.thumb {
        theme.surface_light
    } else {
        color_percent(theme.thumb, 42)
    };
    paint_framed(out, bounds, palette, theme.border, (4.0, shadow));
}

pub(crate) fn label(
    out: &mut Vec<Command>,
    value: &str,
    b: Bounds,
    size: f32,
    color: u32,
    center: bool,
) {
    Label::paint_text(out, value, b, size, color, center);
}

pub(crate) fn estimate(letter: char) -> f32 {
    Label::estimate(letter)
}

/// 按指示器实际外接尺寸分配空间，标签与指示器间隔 8 像素。
pub(crate) fn selection_content(
    bounds: Bounds,
    padding: Option<Insets>,
    indicator_size: f32,
) -> Option<(Bounds, Bounds)> {
    let content = padding
        .unwrap_or(Insets::new(8.0, 0.0, 8.0, 0.0))
        .apply(bounds);
    let size = indicator_size.min(content.width).min(content.height);
    if size < 4.0 {
        return None;
    }
    let indicator = Bounds {
        x: content.x,
        y: content.y + (content.height - size) * 0.5,
        width: size,
        height: size,
    };
    let label = Bounds {
        x: content.x + size + 8.0,
        width: (content.width - size - 8.0).max(0.0),
        ..content
    };
    Some((indicator, label))
}

/// 用统一的矩阵边框绘制选择指示器，并在键盘焦点时添加白色外框。
pub(crate) fn paint_selection_indicator(
    out: &mut Vec<Command>,
    bounds: Bounds,
    disabled: bool,
    selected_color: Option<u32>,
    state: VisualState,
    theme: &MinecraftTheme,
) {
    if disabled {
        paint_framed(
            out,
            bounds,
            Bevel::flat(DISABLED_FACE),
            DISABLED_EDGE,
            (0.0, INK),
        );
        return;
    }

    let pressed = state.press >= 0.5;
    let face = match (selected_color, pressed, state.hovered) {
        (Some(color), true, _) => color_percent(color, 68),
        (Some(color), false, true) => color_percent(color, 82),
        (Some(color), false, false) => color,
        (None, true, _) => theme.surface_light,
        (None, false, true) => theme.muted,
        (None, false, false) => theme.border_muted,
    };
    paint_framed(
        out,
        bounds,
        Bevel::highlighted(face, 20, 10),
        theme.border,
        (0.0, 0),
    );

    if state.focused {
        let color = theme.on_primary;
        let x = bounds.x - 4.0;
        let y = bounds.y - 4.0;
        let side = bounds.width + 8.0;
        rect(out, x, y, side, 2.0, color);
        rect(out, x, y + side - 2.0, side, 2.0, color);
        rect(out, x, y + 2.0, 2.0, side - 4.0, color);
        rect(out, x + side - 2.0, y + 2.0, 2.0, side - 4.0, color);
    }
}

fn color_percent(color: u32, percent: u32) -> u32 {
    let channel = |shift: u32| ((((color >> shift) & 0xff) * percent + 50) / 100) << shift;
    (color & 0xff000000) | channel(16) | channel(8) | channel(0)
}
