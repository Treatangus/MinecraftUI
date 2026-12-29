/*! 带语义配色、标题和关闭操作的提示框。 */

use std::cell::RefCell;
use std::rc::Rc;

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Layout, Node, VisualState,
};

use crate::{
    MinecraftText,
    ore_ui::{Bevel, Elevation, paint_framed, rect},
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

/** 提醒栏关闭按钮的边长。 */
const CLOSE_SIZE: f32 = 28.0;

/** 提示框的语义颜色。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftAlertVariant {
    /** 一般信息提示。 */
    #[default]
    Info,
    /** 成功提示。 */
    Success,
    /** 警告提示。 */
    Warning,
    /** 错误提示。 */
    Error,
}

impl MinecraftAlertVariant {
    /** 解析当前变体所需的主题颜色。 */
    fn colors(self, theme: &MinecraftTheme) -> (u32, u32) {
        match self {
            Self::Info => (theme.info, theme.on_primary),
            Self::Success => (theme.success, theme.on_primary),
            Self::Warning => (theme.warning, theme.on_warning),
            Self::Error => (theme.error, theme.on_primary),
        }
    }
}

/** 提示条可以显示默认文本或自定义子树。 */
enum AlertContent {
    /** 不添加提示正文。 */
    Empty,
    /** 使用原生文字布局。 */
    Text(/** 当前提示文字绑定。 */ Binding<String>),
    /** 由使用方组合提示正文。 */
    Nodes(/** 每次重声明时生成正文节点的函数。 */ Box<dyn Fn() -> Vec<Node>>),
}

impl AlertContent {
    /** 将提示内容转换为可挂载节点。 */
    fn node(&self, id: &'static str, size: f32, color: u32) -> Option<Node> {
        let layout = Layout::default();
        match self {
            Self::Empty => None,
            Self::Text(text) => Some(Node::component(
                id,
                layout,
                MinecraftText::new(text.clone())
                    .font_size(size)
                    .color(color)
                    .wrap(true),
            )),
            Self::Nodes(compose) => Some(Node::column(id, layout, 0.0, compose())),
        }
    }
}

/** 用色彩区分提示级别，可声明标题、正文和关闭按钮。 */
pub struct MinecraftAlert {
    /** 标题文案。 */
    title: AlertContent,
    /** 主体内容。 */
    body: AlertContent,
    /** 当前选用的外观预设。 */
    variant: MinecraftAlertVariant,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 是否显示关闭入口。 */
    closable: Binding<bool>,
    /** 表面的立体边缘高度。 */
    elevation: u8,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 构建操作区域的内容。 */
    actions: Option<crate::NodeContent>,
    /** 影响高度和留白的密度配置。 */
    density: Option<crate::Density>,
}

impl MinecraftAlert {
    /** 创建信息提示框，以及可绑定的默认正文。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            title: AlertContent::Empty,
            body: AlertContent::Text(text.into()),
            variant: MinecraftAlertVariant::default(),
            font_size: 16.0,
            closable: false.into(),
            elevation: 0,
            on_close: None,
            icon: None,
            actions: None,
            density: None,
        }
    }

    /** 使用绑定文案替换正文。支持手动换行。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.body = AlertContent::Text(text.into());
        self
    }

    /** 使用绑定文案替换标题。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = AlertContent::Text(title.into());
        self
    }

    /** 声明自定义正文。重新声明时按同级 ID 匹配子节点。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.body = AlertContent::Nodes(Box::new(compose));
        self
    }

    /** 声明自定义标题，子节点可自行配置文字样式。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title = AlertContent::Nodes(Box::new(compose));
        self
    }

    /** 设置内置标题和正文的逻辑字号，仅接受有限正值。 */
    pub fn font_size(mut self, font_size: f32) -> Self {
        if font_size.is_finite() && font_size > 0.0 {
            self.font_size = font_size;
        }
        self
    }

    /** 切换提示框的语义配色。 */
    pub fn variant(mut self, variant: MinecraftAlertVariant) -> Self {
        self.variant = variant;
        self
    }

    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }
    /** 设置控件内部的布局密度。 */
    pub fn density(mut self, density: crate::Density) -> Self {
        self.density = Some(density);
        self
    }
    /** 在操作区域声明按钮或其他控件。 */
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.actions = Some(Rc::new(compose));
        self
    }

    /** 设置是否显示独立的关闭按钮。 */
    pub fn closable(mut self, closable: impl Into<Binding<bool>>) -> Self {
        self.closable = closable.into();
        self
    }

    /** 设置外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /** 注册关闭请求。由调用方决定何时从界面移除提示框。 */
    pub fn on_close(mut self, on_close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(on_close)));
        self
    }
}

impl Component for MinecraftAlert {
    /** 将提示条的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let (face, color) = self.variant.colors(theme);
        let density = crate::Density::resolve(context, self.density, crate::Density::Standard);
        let (x, y, gap) = match density {
            crate::Density::Compact => (12., 8., 8.),
            crate::Density::Standard => (16., 14., 12.),
            crate::Density::Comfortable => (20., 18., 16.),
        };
        let mut text: Vec<Node> = [
            self.title.node("title", self.font_size, color),
            self.body.node("body", self.font_size, color),
        ]
        .into_iter()
        .flatten()
        .collect();
        if let Some(actions) = &self.actions {
            text.push(Node::row("actions", Layout::default(), gap, actions()));
        }
        let mut row = Vec::new();
        if let Some(icon) = &self.icon {
            let edge = if density == crate::Density::Compact {
                20.
            } else {
                24.
            };
            row.push(Node::component(
                "icon",
                Layout {
                    width: Some(edge),
                    height: Some(edge),
                    ..Default::default()
                },
                crate::MinecraftIcon::named(icon.clone())
                    .size(edge)
                    .color(color),
            ));
        }
        row.push(Node::column("text", Layout::default(), 3.0, text));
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
        /* 内侧留出 2 像素边框和默认内边距。 */
        let layout = Layout {
            margin: Insets::new(x, y, x, y),
            ..Layout::default()
        };
        Element::new(AlertFrame {
            face,
            border: theme.border,
            elevation: Elevation::new(self.elevation, theme.shadow).dimmed(),
        })
        .with_children(0.0, vec![Node::row("content", layout, gap, row)])
    }
}

/** 提示条的底色、外框和强调色。 */
struct AlertFrame {
    /** 表面的基础填充色。 */
    face: u32,
    /** 外框颜色。 */
    border: u32,
    /** 表面的立体边缘高度。 */
    elevation: Elevation,
}

impl ElementExt for AlertFrame {
    /** 提醒条外框不额外占用内容高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 绘制状态提醒的外框和表面。 */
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

/** 处理提示条独立的关闭操作。 */
struct AlertClose {
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
}

impl Component for AlertClose {
    /** 将关闭标记与提醒条的关闭回调关联。 */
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

/** 绘制关闭按钮的交叉图形。 */
struct CloseMark(/** 关闭标记的绘制颜色。 */ u32);

impl ElementExt for CloseMark {
    /** 为关闭标记保留标准按钮高度。 */
    fn height(&self) -> f32 {
        CLOSE_SIZE
    }

    /** 用像素线段绘制提醒条的关闭标记。 */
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
        /* 用两条像素斜线组成关闭符号，窄按钮按可用宽度缩放。 */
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
