/*! 锚点悬浮和键盘聚焦时显示的解释文案。 */

use std::{cell::Cell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Floating,
    FloatingAlign, FloatingPosition, FloatingSide, Insets, Key, Layout, Node, Rect, RectFrame,
    Signal, VisualState,
};

use crate::{
    ore_ui::{Elevation, estimate, label},
    oreui_colors::{INK, TEXT},
};

/** 工具提示的默认字号。 */
const FONT_SIZE: f32 = 14.0;
/** 多行工具提示的行高。 */
const LINE_HEIGHT: f32 = 18.0;
/** 工具提示允许占用的最大宽度。 */
const MAX_WIDTH: f32 = 240.0;

/** 提示框相对触发控件的首选位置。 */
#[derive(Clone, Copy, Debug, Default)]
pub enum MinecraftTooltipPlacement {
    /** 位于上方。 */
    #[default]
    Top,
    /** 位于下方。 */
    Bottom,
    /** 优先显示在锚点的起始侧。 */
    Start,
    /** 优先显示在锚点的末尾侧。 */
    End,
}

impl From<MinecraftTooltipPlacement> for FloatingSide {
    /** 将输入转换为 FloatingSide，保留原值的类型语义。 */
    fn from(value: MinecraftTooltipPlacement) -> Self {
        match value {
            MinecraftTooltipPlacement::Top => Self::Top,
            MinecraftTooltipPlacement::Bottom => Self::Bottom,
            MinecraftTooltipPlacement::Start => Self::Start,
            MinecraftTooltipPlacement::End => Self::End,
        }
    }
}

/** 提示浮层跟随触发控件，离开锚点、失焦或按 Escape 时关闭。 */
pub struct MinecraftTooltip {
    /** 未提供自定义内容时的提示文本。 */
    content: Binding<String>,
    /** 自定义提示的可用宽度和内容声明。 */
    custom_content: Option<(f32, crate::NodeContent)>,
    /** 负责打开并定位浮层的节点。 */
    trigger: Option<Rc<dyn Fn() -> Node>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 相对锚点的首选位置。 */
    placement: MinecraftTooltipPlacement,
    /** 触发提示前的等待时间，单位为毫秒。 */
    delay: Option<u64>,
    /** 是否响应指针悬停。 */
    hover: bool,
    /** 是否响应键盘焦点。 */
    focus: bool,
    /** 触屏按住后触发提示的等待毫秒数。 */
    hold: Option<u64>,
    /** 表面的立体边缘高度。 */
    elevation: u8,
}

impl MinecraftTooltip {
    /** 使用可绑定的提示文本创建悬停提示。 */
    pub fn new(content: impl Into<Binding<String>>) -> Self {
        Self {
            content: content.into(),
            custom_content: None,
            trigger: None,
            disabled: false.into(),
            placement: MinecraftTooltipPlacement::Top,
            delay: None,
            hover: true,
            focus: true,
            hold: Some(500),
            elevation: 0,
        }
    }

    /** 指定负责触发浮层的节点。 */
    pub fn trigger(mut self, trigger: impl Fn() -> Node + 'static) -> Self {
        self.trigger = Some(Rc::new(trigger));
        self
    }

    /** 使用自定义子节点代替提示文字。宽度以逻辑像素指定。 */
    pub fn popup_content(mut self, width: f32, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        if width.is_finite() && width > 0.0 {
            self.custom_content = Some((width.min(MAX_WIDTH), Rc::new(compose)));
        }
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 指定提示相对锚点的首选方向。 */
    pub fn placement(mut self, placement: MinecraftTooltipPlacement) -> Self {
        self.placement = placement;
        self
    }

    /** 延迟单位为毫秒，指针在等待期间离开时取消。 */
    pub fn delay(mut self, delay: u64) -> Self {
        self.delay = Some(delay);
        self
    }

    /** 允许指针悬停触发提示。 */
    pub fn show_on_hover(mut self, show: bool) -> Self {
        self.hover = show;
        self
    }
    /** 允许键盘焦点触发提示。 */
    pub fn show_on_focus(mut self, show: bool) -> Self {
        self.focus = show;
        self
    }
    /** 传入 None 禁用触摸长按，默认阈值为 500 ms。 */
    pub fn long_press_delay(mut self, delay: Option<u64>) -> Self {
        self.hold = delay;
        self
    }

    /** 设置提示浮层外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

/** 维护提示的显示条件、计时和当前可见状态。 */
#[derive(Clone)]
struct TooltipState {
    /** 当前活动项或焦点状态。 */
    active: Signal<bool>,
    /** 是否显示当前内容。 */
    visible: Signal<bool>,
    /** 手动关闭后是否暂时禁止再次触发。 */
    suppressed: Rc<Cell<bool>>,
}

impl Default for TooltipState {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            active: Signal::new(false),
            visible: Signal::new(false),
            suppressed: Rc::new(Cell::new(false)),
        }
    }
}

impl Component for MinecraftTooltip {
    /** 将悬停提示的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let state = context.state(TooltipState::default).clone();
        let content = self.content.get();
        let enabled =
            !self.disabled.get() && (!content.is_empty() || self.custom_content.is_some());
        let Some(trigger) = &self.trigger else {
            return Rect::new(0.0).into();
        };
        let delay = self
            .delay
            .unwrap_or(context.interaction_settings().tooltip_delay);
        let (on_hover, on_focus) = (self.hover, self.focus);
        let mut spec = Floating::new(FloatingPosition::new(
            self.placement.into(),
            FloatingAlign::Center,
            8.0,
        ))
        .on_touch_hold(if enabled { self.hold } else { None }, {
            let state = state.clone();
            move |hover, keyboard_focus, held| {
                let present =
                    enabled && (held || (on_hover && hover) || (on_focus && keyboard_focus));
                if !present {
                    state.suppressed.set(false);
                }
                let active = present && !state.suppressed.get();
                state.active.set(active);
                if !active || held || delay == 0 {
                    state.visible.set(active);
                }
            }
        });
        if enabled && state.visible.get() {
            let dismiss = state.clone();
            spec = spec.on_key(move |key| {
                if key == Key::Escape {
                    dismiss.suppressed.set(true);
                    dismiss.active.set(false);
                    return (dismiss.visible.set(false), None);
                }
                (false, None)
            });
        }
        let popup = (enabled && state.visible.get()).then(|| {
            let elevation = Elevation::inherited(context, self.elevation);
            if let Some((width, compose)) = &self.custom_content {
                return Node::component_with_children(
                    "tip",
                    Layout {
                        width: Some(*width),
                        padding: Some(10.0.into()),
                        ..Layout::default()
                    },
                    TooltipSurface {
                        lines: Vec::new(),
                        elevation,
                    },
                    4.0,
                    compose(),
                );
            }
            let lines = wrap_lines(&content);
            let width = 20.0
                + lines
                    .iter()
                    .map(|line| line.chars().map(estimate).sum::<f32>() * FONT_SIZE)
                    .fold(0.0, f32::max);
            Node::component(
                "tip",
                Layout {
                    width: Some(width.min(MAX_WIDTH)),
                    ..Layout::default()
                },
                TooltipSurface { lines, elevation },
            )
        });
        let root = Element::from(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::floating(
                "tooltip",
                Layout::default(),
                spec,
                Some(trigger()),
                popup,
            )],
        );
        if enabled && delay > 0 {
            let mut started = None;
            root.with_timed_animation(move |now| {
                if !state.active.get() {
                    started = None;
                    return None;
                }
                let start = *started.get_or_insert(now);
                if now.saturating_sub(start) >= delay {
                    state.visible.set(true);
                    None
                } else {
                    Some(delay - now.saturating_sub(start))
                }
            })
        } else {
            root
        }
    }
}

/** 按可用宽度将工具提示文字分行。 */
fn wrap_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        let mut width = 0.0;
        for ch in paragraph.chars() {
            let advance = estimate(ch) * FONT_SIZE;
            if width + advance > MAX_WIDTH - 22.0 && !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                width = 0.0;
            }
            current.push(ch);
            width += advance;
        }
        lines.push(current);
    }
    lines
}

/** 按内容尺寸绘制提示框表面。 */
#[derive(Clone)]
struct TooltipSurface {
    /** 已按可用区域划分的文本行。 */
    lines: Vec<String>,
    /** 表面的立体边缘高度。 */
    elevation: Elevation,
}

impl Component for TooltipSurface {
    /** 把提示文字及其排版结果转换为浮层表面。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for TooltipSurface {
    /** 按提示行数和上下内边距计算总高度。 */
    fn height(&self) -> f32 {
        self.lines.len() as f32 * LINE_HEIGHT + 16.0
    }

    /** 绘制工具提示背景和分行文本。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        self.elevation.paint(out, bounds);
        let surface = RectFrame {
            inset: 2.0,
            depth: 0.0,
            press: 0.0,
            face: INK,
            light: INK,
            shade: INK,
            border: TEXT,
            shadow: INK,
        };
        if let Some(body) = surface.paint(bounds, out) {
            let text = Insets::new(6.0, 4.0, 6.0, 4.0).apply(body);
            for (index, line) in self.lines.iter().enumerate() {
                let line_bounds = Bounds {
                    y: text.y + index as f32 * LINE_HEIGHT,
                    height: LINE_HEIGHT,
                    ..text
                };
                label(out, line, line_bounds, FONT_SIZE, TEXT, false);
            }
        }
    }
}

/** 直接从构造器取值，防止文档按布尔类型猜测默认值。 */
#[cfg(test)]
#[test]
fn documented_default_show_on_hover() {
    let control = MinecraftTooltip::new("帮助");
    crate::verify_default("MinecraftTooltip.show_on_hover", control.hover);
    assert!(!control.show_on_hover(false).hover);
}

/** 直接从构造器取值，防止文档按布尔类型猜测默认值。 */
#[cfg(test)]
#[test]
fn documented_default_show_on_focus() {
    let control = MinecraftTooltip::new("帮助");
    crate::verify_default("MinecraftTooltip.show_on_focus", control.focus);
    assert!(!control.show_on_focus(false).focus);
}

/** 验证触屏长按提示与底层按钮的事件归属。 */
#[cfg(test)]
mod tests {
    use super::*;
    use minecraftui_runtime::Pointer;
    /** 检查长按显示提示后松手不会激活底层按钮。 */
    #[test]
    fn touch_and_release_after_hold_do_not_trigger_underlying_button() {
        let count = Rc::new(Cell::new(0));
        let activated = count.clone();
        let tooltip = MinecraftTooltip::new("Info")
            .long_press_delay(Some(500))
            .trigger(move || {
                let clicks = activated.clone();
                Node::component(
                    "button",
                    Layout {
                        width: Some(120.),
                        height: Some(40.),
                        ..Default::default()
                    },
                    crate::MinecraftButton::new("Go")
                        .on_activate(move |_| clicks.set(clicks.get() + 1)),
                )
            });
        let mut scene = Node::component("help", Layout::default(), tooltip).mount();
        scene.layout(Bounds {
            width: 320.,
            height: 200.,
            ..Default::default()
        });
        let down = Pointer::Down { x: 24., y: 18. };
        let up = Pointer::Up { x: 24., y: 18. };
        assert!(scene.touch_at(down, 0));
        scene.tick(20);
        scene.tick(501);
        scene.tick(502);
        let mut commands = Vec::new();
        scene.paint(&mut commands);
        assert!(
            commands
                .iter()
                .any(|c| matches!(c,Command::LabelText{text,..} if text == "Info")),
            "{commands:?}"
        );
        scene.touch_at(up, 510);
        assert_eq!(count.get(), 0);
        scene.tick(520);
        scene.touch_at(down, 650);
        scene.touch_at(up, 690);
        assert_eq!(count.get(), 1);
    }
}
