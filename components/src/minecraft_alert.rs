//! 带语义配色、标题和关闭操作的提示框。

use std::cell::RefCell;
use std::rc::Rc;

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Label, Layout, Node, VisualState,
};

use crate::{
    ore_ui::{Bevel, Elevation, paint_framed, rect},
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

const CLOSE_SIZE: f32 = 28.0;

type CloseHandler = Rc<RefCell<dyn FnMut()>>;

/// 提示框的语义颜色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftAlertVariant {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl MinecraftAlertVariant {
    fn colors(self, theme: &MinecraftTheme) -> (u32, u32) {
        match self {
            Self::Info => (theme.info, theme.on_primary),
            Self::Success => (theme.success, theme.on_primary),
            Self::Warning => (theme.warning, theme.on_warning),
            Self::Error => (theme.error, theme.on_primary),
        }
    }
}

enum AlertContent {
    Empty,
    Text(Binding<String>),
    Nodes(Box<dyn Fn() -> Vec<Node>>),
}

impl AlertContent {
    fn node(&self, id: &'static str, size: f32, color: u32) -> Option<Node> {
        let layout = Layout::default();
        match self {
            Self::Empty => None,
            Self::Text(text) => Some(Node::component(
                id,
                layout,
                AlertText {
                    text: text.clone(),
                    size,
                    color,
                },
            )),
            Self::Nodes(compose) => Some(Node::column(id, layout, 0.0, compose())),
        }
    }
}

/// 用色彩区分提示级别，可声明标题、正文和关闭按钮。
pub struct MinecraftAlert {
    title: AlertContent,
    body: AlertContent,
    variant: MinecraftAlertVariant,
    font_size: f32,
    closable: Binding<bool>,
    elevation: u8,
    on_close: Option<CloseHandler>,
}

impl MinecraftAlert {
    /// 创建信息提示框，以及可绑定的默认正文。
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            title: AlertContent::Empty,
            body: AlertContent::Text(text.into()),
            variant: MinecraftAlertVariant::default(),
            font_size: 16.0,
            closable: false.into(),
            elevation: 0,
            on_close: None,
        }
    }

    /// 使用绑定文案替换正文。支持手动换行。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.body = AlertContent::Text(text.into());
        self
    }

    /// 使用绑定文案替换标题。
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = AlertContent::Text(title.into());
        self
    }

    /// 声明自定义正文。重新声明时按同级 ID 匹配子节点。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.body = AlertContent::Nodes(Box::new(compose));
        self
    }

    /// 声明自定义标题，子节点可自行配置文字样式。
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title = AlertContent::Nodes(Box::new(compose));
        self
    }

    /// 设置内置标题和正文的逻辑字号，仅接受有限正值。
    pub fn font_size(mut self, font_size: f32) -> Self {
        if font_size.is_finite() && font_size > 0.0 {
            self.font_size = font_size;
        }
        self
    }

    /// 切换提示框的语义配色。
    pub fn variant(mut self, variant: MinecraftAlertVariant) -> Self {
        self.variant = variant;
        self
    }

    /// 设置是否显示独立的关闭按钮。
    pub fn closable(mut self, closable: impl Into<Binding<bool>>) -> Self {
        self.closable = closable.into();
        self
    }

    /// 设置外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /// 注册关闭请求。由调用方决定何时从界面移除提示框。
    pub fn on_close(mut self, on_close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(on_close)));
        self
    }
}

impl Component for MinecraftAlert {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let theme = cx.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let (face, color) = self.variant.colors(theme);
        let text = [
            self.title.node("title", self.font_size, color),
            self.body.node("body", self.font_size, color),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut row = vec![Node::column("text", Layout::default(), 3.0, text)];
        if self.closable.get() {
            let layout = Layout {
                width: Some(CLOSE_SIZE),
                height: Some(CLOSE_SIZE),
                ..Layout::default()
            };
            let close = AlertClose {
                color,
                on_close: self.on_close.clone(),
            };
            row.push(Node::component("close", layout, close));
        }
        // 内侧留出 2 像素边框和默认内边距。
        let layout = Layout {
            margin: Insets::new(16.0, 14.0, 16.0, 14.0),
            ..Layout::default()
        };
        Element::new(AlertFrame {
            face,
            border: theme.border,
            elevation: Elevation::new(self.elevation, theme.shadow).dimmed(),
        })
        .with_children(0.0, vec![Node::row("content", layout, 12.0, row)])
    }
}

struct AlertFrame {
    face: u32,
    border: u32,
    elevation: Elevation,
}

impl ElementExt for AlertFrame {
    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        self.elevation.paint(out, bounds);
        paint_framed(
            out,
            bounds,
            Bevel::highlighted(self.face, 20, 12),
            self.border,
            (0.0, 0),
        );
    }
}

struct AlertText {
    text: Binding<String>,
    size: f32,
    color: u32,
}

impl Component for AlertText {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self {
            text: self.text.clone(),
            size: self.size,
            color: self.color,
        })
    }
}

impl ElementExt for AlertText {
    fn height(&self) -> f32 {
        self.text.get().lines().count() as f32 * (self.size + 7.0)
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let height = self.size + 7.0;
        for (index, line) in self.text.get().lines().enumerate() {
            let line_bounds = Bounds {
                y: bounds.y + index as f32 * height,
                height,
                ..bounds
            };
            Label::paint_text(out, line, line_bounds, self.size, self.color, false);
        }
    }
}

struct AlertClose {
    color: u32,
    on_close: Option<CloseHandler>,
}

impl Component for AlertClose {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let handler = self.on_close.clone();
        Element::new(CloseMark(self.color)).with_activation(Activation::button(
            false.into(),
            move |_| {
                if let Some(handler) = &handler {
                    handler.borrow_mut()();
                }
                None
            },
        ))
    }
}

struct CloseMark(u32);

impl ElementExt for CloseMark {
    fn height(&self) -> f32 {
        CLOSE_SIZE
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        if state.hovered {
            rect(out, x, y, width, height, 0x26ffffff);
        }
        if state.focused {
            let edge = 1.0_f32.min(width * 0.5).min(height * 0.5);
            rect(out, x, y, width, edge, self.0);
            rect(out, x, y + height - edge, width, edge, self.0);
            rect(out, x, y + edge, edge, height - 2.0 * edge, self.0);
            rect(
                out,
                x + width - edge,
                y + edge,
                edge,
                height - 2.0 * edge,
                self.0,
            );
        }
        // 用两条像素斜线组成关闭符号，窄按钮按可用宽度缩放。
        let step = (width.min(height) / 7.0).min(2.0);
        let left = x + (width - step * 7.0) * 0.5;
        let top = y + (height - step * 7.0) * 0.5;
        for index in 0..7 {
            let y = top + index as f32 * step;
            rect(out, left + index as f32 * step, y, step, step, self.0);
            if index != 3 {
                rect(out, left + (6 - index) as f32 * step, y, step, step, self.0);
            }
        }
    }
}
