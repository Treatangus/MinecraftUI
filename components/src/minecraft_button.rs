//! 用基础矩形和标签组合 Minecraft 按钮，并提供预设配色和激活反馈。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Control, Element,
    ElementExt, InputSource, Insets, Label, Rect, RectFrame, Sound, TextMetrics, VisualState,
};

use crate::minecraft_defaults_provider::MinecraftDefaults;
use crate::minecraft_icon::paint_named_icon;
use crate::ore_ui::{
    self, Bevel, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK,
};
use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

const LABEL_PADDING: Insets = Insets {
    left: 6.0,
    top: 0.0,
    right: 6.0,
    bottom: 0.0,
};
const ICON_GAP: f32 = 6.0;

/// 按钮的内置配色预设。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftButtonStyle {
    #[default]
    Gray,
    Green,
    Red,
    Realms,
    Plain,
}

#[derive(Clone, Copy)]
struct Palette {
    face: u32,
    hovered: u32,
    pressed: u32,
    shadow: u32,
    text: u32,
    resting_highlight: (u8, u8),
    interactive_highlight: (u8, u8),
}

impl MinecraftButtonStyle {
    fn palette(self, theme: &MinecraftTheme) -> Palette {
        match self {
            Self::Gray => Palette {
                face: theme.secondary,
                hovered: theme.secondary_hover,
                pressed: theme.secondary_active,
                shadow: theme.surface_light,
                text: theme.on_secondary,
                resting_highlight: (60, 40),
                interactive_highlight: (80, 60),
            },
            Self::Green => Palette {
                face: theme.primary,
                hovered: theme.primary_hover,
                pressed: theme.primary_active,
                shadow: theme.primary_active,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (40, 30),
            },
            Self::Red => Palette {
                face: theme.error,
                hovered: theme.error_hover,
                pressed: theme.error_active,
                shadow: theme.error_active,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (50, 40),
            },
            Self::Realms => Palette {
                face: 0xff7345e5,
                hovered: 0xff5d2cc6,
                pressed: 0xff4a1cac,
                shadow: 0xff4a1cac,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (40, 30),
            },
            Self::Plain => Palette {
                face: 0,
                hovered: theme.surface_light,
                pressed: theme.surface,
                shadow: 0,
                text: theme.text,
                resting_highlight: (0, 0),
                interactive_highlight: (0, 0),
            },
        }
    }

    fn sound(self) -> Sound {
        match self {
            Self::Green => Sound::Button,
            _ => Sound::Click,
        }
    }
}

type ClickHandler = Rc<RefCell<dyn FnMut(InputSource)>>;

/// 可由 MinecraftDefaultsProvider 为后代按钮提供的默认样式。
#[derive(Clone, Copy, Default)]
pub struct MinecraftButtonDefaults {
    pub style: Option<MinecraftButtonStyle>,
    pub font_size: Option<f32>,
}

/// Minecraft 风格按钮。通过激活处理器统一响应指针和键盘。
pub struct MinecraftButton {
    disabled: Binding<bool>,
    label: Binding<String>,
    icon: Option<Binding<String>>,
    icon_size: f32,
    draws_label: bool,
    font_size: Option<f32>,
    style: Option<MinecraftButtonStyle>,
    color: Option<Binding<u32>>,
    on_activate: Option<ClickHandler>,
}

impl MinecraftButton {
    /// 使用绿色预设创建带点击回调的按钮。
    pub fn new(label: impl Into<String>, mut on_click: impl FnMut() + 'static) -> Self {
        let label: String = label.into();
        Self::with_text(label)
            .style(MinecraftButtonStyle::Green)
            .on_activate(move |_| on_click())
    }

    /// 创建灰色按钮，标签可以是固定文案或响应式绑定。
    pub fn with_text(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            label: text.into(),
            icon: None,
            icon_size: DEFAULT_ICON_SIZE,
            draws_label: true,
            font_size: None,
            style: None,
            color: None,
            on_activate: None,
        }
    }

    /// 设置默认标签。文案可随绑定值更新。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.label = text.into();
        self
    }

    /// 显示内置图标。图标和文字组成一个居中的整体。
    pub fn icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// 设置图标的逻辑边长。可用空间不足时自动缩小。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /// 由布局节点绘制子内容，按钮继续负责边框、状态和激活。
    pub fn with_children(mut self) -> Self {
        self.draws_label = false;
        self
    }

    /// 设置默认标签的逻辑字号。只接受有限正值。
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = Some(size);
        }
        self
    }

    /// 设置按钮配色预设。禁用时使用专用配色。
    pub fn style(mut self, style: MinecraftButtonStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// 用自定义 ARGB 面色生成悬停和按下颜色。
    pub fn color(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// 禁用时保留布局，停止接收焦点和激活。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 在激活后报告事件来自指针还是键盘。
    pub fn on_activate(mut self, on_activate: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(on_activate)));
        self
    }

    fn natural_height(&self) -> f32 {
        button_height(self.font_size.unwrap_or(17.0))
    }

    fn palette(&self, style: MinecraftButtonStyle, theme: &MinecraftTheme) -> Palette {
        if let Some(color) = &self.color {
            let face = color.get();
            let pressed = darken(face, 68);
            Palette {
                face,
                hovered: darken(face, 82),
                pressed,
                shadow: pressed,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (40, 30),
            }
        } else {
            style.palette(theme)
        }
    }

    fn paint_body(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let disabled = self.disabled.get();
        let palette = self.palette(self.style.unwrap_or_default(), &ORE_COLORS);
        let frame = button_frame(palette, INK, disabled, state);
        if let Some(label_bounds) = frame.paint(bounds, out)
            && self.draws_label
        {
            self.label_content(
                self.font_size.unwrap_or(17.0),
                label_color(palette, disabled).into(),
                None,
            )
            .paint(label_bounds, Some(padding), state, out);
        }
    }

    fn label_content(
        &self,
        font_size: f32,
        color: Binding<u32>,
        metrics: Option<Rc<TextMetrics>>,
    ) -> ButtonLabel {
        ButtonLabel {
            text: self.label.clone(),
            icon: self.icon.clone(),
            font_size,
            icon_size: self.icon_size,
            color,
            metrics,
        }
    }
}

impl Component for MinecraftButton {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let defaults = cx.inherited::<MinecraftDefaults>();
        let defaults = defaults
            .as_deref()
            .and_then(MinecraftDefaults::get::<Self, MinecraftButtonDefaults>)
            .copied()
            .unwrap_or_default();
        let style = self.style.or(defaults.style).unwrap_or_default();
        let theme = cx.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let palette = self.palette(style, theme);
        let border = theme.border;
        let font_size = self
            .font_size
            .or(defaults.font_size)
            .filter(|size| size.is_finite() && *size > 0.0)
            .unwrap_or(17.0);
        let font_size = cx.font_size(font_size);
        let disabled = self.disabled.clone();
        let mut root = Rect::new(button_height(font_size))
            .with_frame(move |state| button_frame(palette, border, disabled.get(), state));
        if self.draws_label {
            let disabled = self.disabled.clone();
            let color = Binding::derive(move || label_color(palette, disabled.get()));
            root = if self.icon.is_some() {
                root.with_foreground(
                    self.label_content(font_size, color, cx.inherited::<TextMetrics>()),
                    LABEL_PADDING,
                )
            } else {
                root.with_label(
                    Label::new(self.label.clone(), font_size, color)
                        .with_metrics(cx.inherited::<TextMetrics>())
                        .centered(),
                    LABEL_PADDING,
                )
            };
        } else {
            root = root.with_moving_children();
        }
        let callback = self.on_activate.clone();
        let root: Element = root.into();
        root.with_activation(Activation::button(self.disabled.clone(), move |source| {
            Some(run_activation(style.sound(), callback.as_ref(), source))
        }))
        .with_accessibility_label(self.label.clone())
    }
}

struct ButtonLabel {
    text: Binding<String>,
    icon: Option<Binding<String>>,
    font_size: f32,
    icon_size: f32,
    color: Binding<u32>,
    metrics: Option<Rc<TextMetrics>>,
}

impl ElementExt for ButtonLabel {
    fn intrinsic_width(&self) -> Option<f32> {
        let text = self.text.get();
        let width = TextMetrics::measure_with(
            self.metrics.as_deref(),
            &text,
            self.font_size,
            f32::INFINITY,
        )
        .width()
        .ceil();
        let has_icon = self
            .icon
            .as_ref()
            .is_some_and(|name| !name.get().is_empty());
        if !has_icon {
            return Some(width);
        }
        let gap = if text.is_empty() { 0.0 } else { ICON_GAP };
        Some(width + self.icon_size + gap)
    }

    fn height(&self) -> f32 {
        self.font_size.max(self.icon_size)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or(LABEL_PADDING).apply(bounds);
        let text = self.text.get();
        let color = self.color.get();
        let font_size = self.font_size;
        let icon = self.icon.as_ref().map(Binding::get);
        let Some(icon) = icon.as_deref().filter(|icon| !icon.is_empty()) else {
            Label::paint_text(out, &text, bounds, font_size, color, true);
            return;
        };
        let has_text =
            !text.is_empty() && bounds.width >= font_size + ICON_GAP && bounds.height >= font_size;
        let gap = if has_text { ICON_GAP } else { 0.0 };
        let icon_limit = if has_text {
            bounds.width - gap - font_size
        } else {
            bounds.width
        };
        let icon_size = self.icon_size.min(bounds.height).min(icon_limit);
        let text_width = if has_text {
            TextMetrics::measure_with(
                self.metrics.as_deref(),
                &text,
                font_size,
                bounds.width - icon_size - gap,
            )
            .width()
        } else {
            0.0
        };
        let gap = if text_width > 0.0 { gap } else { 0.0 };
        // 图标和文字共用计算出的中心，且保持同一个垂直对齐基准。
        let x = bounds.x + (bounds.width - icon_size - gap - text_width) * 0.5;
        if !paint_named_icon(
            icon,
            icon_size,
            color,
            Bounds {
                x,
                width: icon_size,
                ..bounds
            },
            out,
        ) {
            Label::paint_text(out, &text, bounds, font_size, color, true);
            return;
        }
        if has_text {
            let text_bounds = Bounds {
                x: x + icon_size + gap,
                width: text_width,
                ..bounds
            };
            Label::paint_text(out, &text, text_bounds, font_size, color, true);
        }
    }
}

pub(crate) fn button_height(font_size: f32) -> f32 {
    54.0_f32.max(font_size + 20.0)
}

fn button_frame(palette: Palette, border: u32, disabled: bool, state: VisualState) -> RectFrame {
    // 禁用配色覆盖按钮预设，重新启用时仍使用原预设。
    let (bevel, border, shadow, press) = if disabled {
        (
            Bevel::flat(DISABLED_FACE),
            DISABLED_EDGE,
            DISABLED_SHADOW,
            0.0,
        )
    } else {
        let interactive = state.hovered || state.focused;
        let color = if interactive && state.press >= 0.5 {
            palette.pressed
        } else if interactive {
            palette.hovered
        } else {
            palette.face
        };
        let (light, shade) = if interactive {
            palette.interactive_highlight
        } else {
            palette.resting_highlight
        };
        (
            if light == 0 && shade == 0 {
                Bevel::flat(color)
            } else {
                Bevel::highlighted(color, light, shade)
            },
            border,
            palette.shadow,
            state.press.clamp(0.0, 1.0),
        )
    };
    RectFrame {
        inset: 2.0,
        depth: if shadow >> 24 == 0 { 0.0 } else { 4.0 },
        press,
        face: bevel.face,
        light: bevel.light,
        shade: bevel.shade,
        border,
        shadow,
    }
}

fn label_color(palette: Palette, disabled: bool) -> u32 {
    if disabled {
        DISABLED_TEXT
    } else {
        palette.text
    }
}

fn darken(color: u32, percent: u32) -> u32 {
    let channel = |shift: u32| ((((color >> shift) & 0xff) * percent + 50) / 100) << shift;
    (color & 0xff000000) | channel(16) | channel(8) | channel(0)
}

fn run_activation(cue: Sound, callback: Option<&ClickHandler>, source: InputSource) -> Sound {
    // 先确定音效，再执行可能改变禁用绑定的应用回调。
    if let Some(callback) = callback {
        (callback.borrow_mut())(source);
    }
    cue
}

impl Control for MinecraftButton {
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    fn height(&self) -> f32 {
        self.natural_height()
    }

    fn focusable(&self) -> bool {
        true
    }

    fn disabled(&self) -> bool {
        self.disabled.get()
    }

    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>) {
        self.paint_body(bounds, LABEL_PADDING, state, out);
    }

    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint_body(bounds, padding, state, out);
    }

    fn activate(&mut self) -> Option<Sound> {
        self.activate_from(InputSource::Keyboard)
    }

    fn activate_from(&mut self, source: InputSource) -> Option<Sound> {
        let cue =
            ore_ui::activation_sound(self.disabled.get(), self.style.unwrap_or_default().sound())?;
        Some(run_activation(cue, self.on_activate.as_ref(), source))
    }
}
