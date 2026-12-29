/*! 命名图标及沿素材边缘移动的选中白线。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::{
    MinecraftIconSet, MinecraftTheme,
    minecraft_icon::{fitted_bounds, paint_named_icon_bounds},
    ore_ui::rect,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

/** 图标选中动效持续的毫秒数。 */
const DURATION_MS: u64 = 450;
/** 独立图标用于跟踪选中状态的标识。 */
const STANDALONE_KEY: &str = "icon";

/** 绘制原有图标，在选中状态变化时播放一次白线动画。 */
pub struct MinecraftIconFrame {
    /** 用于展示的图标资源。 */
    icon: Binding<String>,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 当前选中状态。 */
    selected: Binding<bool>,
}

impl MinecraftIconFrame {
    /** 为指定图标创建图标选中动画。 */
    pub fn new(icon: impl Into<Binding<String>>) -> Self {
        Self {
            icon: icon.into(),
            icon_size: DEFAULT_ICON_SIZE,
            selected: false.into(),
        }
    }

    /** 设置固定或响应式图标名，彩色资源使用 `mc-x-` 前缀。 */
    pub fn icon(mut self, icon: impl Into<Binding<String>>) -> Self {
        self.icon = icon.into();
        self
    }

    /** 设置图标边长，轨迹沿缩放后的图标轮廓播放。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 由未选中变为选中时播放。首次挂载已选中状态时直接显示素材。 */
    pub fn selected(mut self, selected: impl Into<Binding<bool>>) -> Self {
        self.selected = selected.into();
        self
    }
}

impl Component for MinecraftIconFrame {
    /** 将图标选中动画的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let trail = context
            .state(|| Rc::new(RefCell::new(IconSelectionTrail::default())))
            .clone();
        let selected = self.selected.get();
        trail
            .borrow_mut()
            .select(selected.then_some(STANDALONE_KEY));
        let color = context
            .inherited::<MinecraftTheme>()
            .map_or(0xffffffff, |theme| theme.text);
        let face = Element::new(IconFrameFace {
            name: self.icon.get(),
            size: self.icon_size,
            color,
            trail: trail.clone(),
        });
        if selected {
            face.with_animation(move |now| trail.borrow_mut().advance(now))
        } else {
            face
        }
    }
}

/** 图标选择效果的绘制表面。 */
struct IconFrameFace {
    /** 供查找或显示使用的名称。 */
    name: String,
    /** 图标的逻辑尺寸。 */
    size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 图标切换时沿用的轨迹状态。 */
    trail: Rc<RefCell<IconSelectionTrail>>,
}

impl ElementExt for IconFrameFace {
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.size)
    }

    /** 为选中图标的外框预留指定边长。 */
    fn height(&self) -> f32 {
        self.size
    }

    /** 绘制带有选中动效的图标。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let slot = fitted_bounds(
            padding.unwrap_or_default().apply(bounds),
            self.size,
            1.0,
            1.0,
        );
        paint_selection_icon(
            out,
            slot,
            &self.name,
            self.color,
            &self.trail.borrow(),
            STANDALONE_KEY,
        );
    }
}

/** 在图标切换期间保留上一帧的轨迹状态。 */
#[derive(Default)]
pub(crate) struct IconSelectionTrail {
    /** 是否已有可用于过渡的上次显示状态。 */
    initialized: bool,
    /** 当前选中的业务项。 */
    selection: Option<String>,
    /** 在相邻帧之间保留的运动状态。 */
    motion: Option<TrailMotion>,
}

/** 按时间控制选中轨迹的显隐与位置。 */
struct TrailMotion {
    /** 动画的起始时刻。 */
    started: Option<u64>,
    /** 归一化动画进度。 */
    progress: f32,
}

impl IconSelectionTrail {
    /** 同一个选中项重绘时延续原进度。取消选中时立即清除轨迹。 */
    pub(crate) fn select(&mut self, key: Option<&str>) {
        if self.initialized && self.selection.as_deref() == key {
            return;
        }
        self.selection = key.map(str::to_owned);
        self.motion = (self.initialized && key.is_some()).then_some(TrailMotion {
            started: None,
            progress: 0.0,
        });
        self.initialized = true;
    }

    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    pub(crate) fn advance(&mut self, now: u64) -> bool {
        let Some(motion) = &mut self.motion else {
            return false;
        };
        let started = *motion.started.get_or_insert(now);
        let elapsed = now.saturating_sub(started);
        if elapsed >= DURATION_MS {
            self.motion = None;
            /* 请求最后一帧，清除上一帧绘制的白线。 */
            return true;
        }
        motion.progress = elapsed as f32 / DURATION_MS as f32;
        true
    }

    /** 绘制切换前后的图标和选中轨迹。 */
    pub(crate) fn paint(&self, out: &mut Vec<Command>, bounds: Bounds, key: &str) {
        if self.selection.as_deref() != Some(key) {
            return;
        }
        let Some(motion) = &self.motion else {
            return;
        };
        let edge = (bounds.width.min(bounds.height) / 12.0).clamp(0.0, 3.0);
        if edge <= 0.0 {
            return;
        }
        let progress = motion.progress;
        let path = bounds.width + bounds.height;
        let center = path * (0.11 + 0.79 * progress);
        let length = path * 0.25 * (std::f32::consts::PI * progress).sin();
        let start = center - length * 0.5;
        /* 两条白线沿相反方向移动，分别绕过右上角和左下角。 */
        paint_segment(out, bounds, edge, start, length);
        paint_segment(out, bounds, edge, -start - length, length);
    }
}

/** 按当前图标集绘制选中图标和动画轨迹。 */
pub(crate) fn paint_selection_icon(
    out: &mut Vec<Command>,
    slot: Bounds,
    name: &str,
    color: u32,
    trail: &IconSelectionTrail,
    key: &str,
) {
    paint_selection_icon_in_set(
        out,
        slot,
        MinecraftIconSet::from_name(name.trim()),
        name,
        color,
        trail,
        key,
    );
}

/** 使用指定图标集绘制选中图标和动画轨迹。 */
pub(crate) fn paint_selection_icon_in_set(
    out: &mut Vec<Command>,
    slot: Bounds,
    set: MinecraftIconSet,
    name: &str,
    color: u32,
    trail: &IconSelectionTrail,
    key: &str,
) {
    if let Some(bounds) = paint_named_icon_bounds(set, name, color, slot, out) {
        trail.paint(out, bounds, key);
    }
}

/** 绘制选中框动画中的单段边线。 */
fn paint_segment(out: &mut Vec<Command>, bounds: Bounds, edge: f32, start: f32, length: f32) {
    let Bounds {
        x,
        y,
        width,
        height,
    } = bounds;
    let perimeter = 2.0 * (width + height);
    let start = start.rem_euclid(perimeter);
    let mut edge_start = 0.0;
    /* 依次与上、右、下、左边取交集，跨过左上角时绘制下一圈的开头。 */
    for (side, span) in [width, height, width, height, width]
        .into_iter()
        .enumerate()
    {
        let from = (start - edge_start).clamp(0.0, span);
        let to = (start + length - edge_start).clamp(0.0, span);
        edge_start += span;
        let len = to - from;
        if len <= 0.0 {
            continue;
        }
        let segment = match side {
            1 => (x + width - edge, y + from, edge, len),
            2 => (x + width - to, y + height - edge, len, edge),
            3 => (x, y + height - to, edge, len),
            _ => (x + from, y, len, edge),
        };
        rect(out, segment.0, segment.1, segment.2, segment.3, 0xffffffff);
    }
}
