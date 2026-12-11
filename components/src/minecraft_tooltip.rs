//! 锚点悬浮和键盘聚焦时显示的解释文案。

use std::{cell::Cell, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Floating,
    FloatingAlign, FloatingPosition, FloatingSide, Insets, Key, Layout, Node, Rect, RectFrame,
    Signal, VisualState,
};

use crate::{
    ore_ui::{Elevation, estimate, label},
    oreui_colors::{INK, TEXT},
};

const FONT_SIZE: f32 = 14.0;
const LINE_HEIGHT: f32 = 18.0;
const MAX_WIDTH: f32 = 240.0;

#[derive(Clone, Copy, Debug, Default)]
pub enum MinecraftTooltipPlacement {
    #[default]
    Top,
    Bottom,
    Start,
    End,
}

impl From<MinecraftTooltipPlacement> for FloatingSide {
    fn from(value: MinecraftTooltipPlacement) -> Self {
        match value {
            MinecraftTooltipPlacement::Top => Self::Top,
            MinecraftTooltipPlacement::Bottom => Self::Bottom,
            MinecraftTooltipPlacement::Start => Self::Start,
            MinecraftTooltipPlacement::End => Self::End,
        }
    }
}

/// 提示浮层跟随触发控件，离开锚点、失焦或按 Escape 时关闭。
pub struct MinecraftTooltip {
    content: Binding<String>,
    custom_content: Option<(f32, Rc<dyn Fn() -> Vec<Node>>)>,
    trigger: Option<Rc<dyn Fn() -> Node>>,
    disabled: Binding<bool>,
    placement: MinecraftTooltipPlacement,
    delay: u64,
    elevation: u8,
}

impl MinecraftTooltip {
    pub fn new(content: impl Into<Binding<String>>) -> Self {
        Self {
            content: content.into(),
            custom_content: None,
            trigger: None,
            disabled: false.into(),
            placement: MinecraftTooltipPlacement::Top,
            delay: 0,
            elevation: 0,
        }
    }

    pub fn trigger(mut self, trigger: impl Fn() -> Node + 'static) -> Self {
        self.trigger = Some(Rc::new(trigger));
        self
    }

    /// 使用自定义子节点代替提示文字。宽度以逻辑像素指定。
    pub fn popup_content(mut self, width: f32, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        if width.is_finite() && width > 0.0 {
            self.custom_content = Some((width.min(MAX_WIDTH), Rc::new(compose)));
        }
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn placement(mut self, placement: MinecraftTooltipPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// 延迟单位为毫秒，指针在等待期间离开时取消。
    pub fn delay(mut self, delay: u64) -> Self {
        self.delay = delay;
        self
    }

    /// 设置提示浮层外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

#[derive(Clone)]
struct TooltipState {
    active: Signal<bool>,
    visible: Signal<bool>,
    suppressed: Rc<Cell<bool>>,
}

impl Default for TooltipState {
    fn default() -> Self {
        Self {
            active: Signal::new(false),
            visible: Signal::new(false),
            suppressed: Rc::new(Cell::new(false)),
        }
    }
}

impl Component for MinecraftTooltip {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let state = cx.state(TooltipState::default).clone();
        let content = self.content.get();
        let enabled =
            !self.disabled.get() && (!content.is_empty() || self.custom_content.is_some());
        let Some(trigger) = &self.trigger else {
            return Rect::new(0.0).into();
        };
        let mut spec = Floating::new(FloatingPosition::new(
            self.placement.into(),
            FloatingAlign::Center,
            8.0,
        ))
        .on_presence({
            let state = state.clone();
            let delay = self.delay;
            move |hover, keyboard_focus| {
                let present = enabled && (hover || keyboard_focus);
                if !present {
                    state.suppressed.set(false);
                }
                let active = present && !state.suppressed.get();
                state.active.set(active);
                if !active || delay == 0 {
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
            let elevation = Elevation::inherited(cx, self.elevation);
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
        if enabled && self.delay > 0 {
            let delay = self.delay;
            let mut started = None;
            root.with_animation(move |now| {
                if !state.active.get() {
                    started = None;
                    return false;
                }
                let start = *started.get_or_insert(now);
                if now.saturating_sub(start) >= delay {
                    state.visible.set(true);
                    false
                } else {
                    true
                }
            })
        } else {
            root
        }
    }
}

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

#[derive(Clone)]
struct TooltipSurface {
    lines: Vec<String>,
    elevation: Elevation,
}

impl Component for TooltipSurface {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for TooltipSurface {
    fn height(&self) -> f32 {
        self.lines.len() as f32 * LINE_HEIGHT + 16.0
    }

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
