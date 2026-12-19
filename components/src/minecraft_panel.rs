//! 带标题、操作区、正文和底部区域的静态 Ore UI 面板。

use std::rc::Rc;

use minecraftui_core::{
    Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext, Element,
    ElementExt, Insets, Label, Layout, Node, RectFrame, VisualState,
};

use crate::minecraft_scroll_view::MinecraftScrollView;
use crate::ore_ui::rect;
use crate::oreui_colors::{BACKGROUND, INK, SURFACE};
use crate::oreui_size::BORDER_WIDTH as BORDER;
use crate::oreui_theme::MinecraftTheme;

const TITLE_COLOR: u32 = 0xffffffff;
const SUBTITLE_COLOR: u32 = 0xffd0d1d4;
const BODY_PADDING: f32 = 14.0;

type Slot = Rc<dyn Fn() -> Vec<Node>>;

/// 将头部、正文和底部组成一个独立区域，子控件保留自身输入能力。
#[derive(Clone, Default)]
pub struct MinecraftPanel {
    title: Option<Binding<String>>,
    subtitle: Option<Binding<String>>,
    header: Option<Slot>,
    actions: Option<Slot>,
    body: Option<Slot>,
    footer: Option<Slot>,
    actions_width: Option<f32>,
    body_height: Option<f32>,
    gap: f32,
}

impl MinecraftPanel {
    /// 创建没有标题和底部的面板。
    pub fn new() -> Self {
        Self::default()
    }

    /// 声明默认头部标题。自定义头部会替代该字段。
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 声明默认头部副标题。
    pub fn subtitle(mut self, subtitle: impl Into<Binding<String>>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// 自定义头部左侧的声明内容。
    pub fn header(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.header = Some(Rc::new(compose));
        self
    }

    /// 在头部右侧声明可交互的操作内容。
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.actions = Some(Rc::new(compose));
        self
    }

    /// 为操作区指定逻辑像素宽度。默认保留 120 逻辑像素。
    pub fn actions_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.actions_width = Some(width);
        }
        self
    }

    /// 声明正文子节点。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.body = Some(Rc::new(compose));
        self
    }

    /// 设置正文子节点间距，单位为逻辑像素。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// 设置独立滚动正文的高度，头部和底部保持在正文视口之外。
    pub fn body_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.body_height = Some(height);
        }
        self
    }

    /// 声明底部区域，可用于放置独立的操作控件。
    pub fn footer(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.footer = Some(Rc::new(compose));
        self
    }

    /// 默认在两逻辑像素的框线以内摆放三个区域。
    pub fn into_node(self, id: impl Into<String>, layout: Layout) -> Node {
        Node::component(id, layout, self)
    }

    fn default_header(&self) -> Vec<Node> {
        [
            ("title", self.title.as_ref(), 24.0, 29.0, TITLE_COLOR),
            (
                "subtitle",
                self.subtitle.as_ref(),
                13.0,
                16.0,
                SUBTITLE_COLOR,
            ),
        ]
        .into_iter()
        .filter_map(|(id, text, size, height, color)| {
            let text = text?.get();
            (!text.is_empty()).then(|| {
                Node::component(
                    id,
                    Layout {
                        height: Some(height),
                        ..Layout::default()
                    },
                    PanelLabel {
                        text: text.into(),
                        size,
                        color,
                    },
                )
            })
        })
        .collect()
    }

    fn header_node(&self, colors: PanelColors) -> Option<Node> {
        let title = self
            .header
            .as_ref()
            .map_or_else(|| self.default_header(), |slot| slot());
        if title.is_empty() && self.header.is_none() && self.actions.is_none() {
            return None;
        }

        let mut regions = vec![Node::column("title_area", Layout::default(), 4.0, title)];
        if let Some(actions) = &self.actions {
            regions.push(Node::row(
                "actions",
                Layout {
                    width: Some(self.actions_width.unwrap_or(120.0)),
                    ..Layout::default()
                },
                6.0,
                actions(),
            ));
        }
        let content = Node::row("header_content", Layout::default(), 12.0, regions);
        Some(Node::component_with_children(
            "header",
            Layout {
                padding: Some(Insets::new(12.0, 12.0, 12.0, 10.0 + BORDER)),
                ..Layout::default()
            },
            PanelBand {
                footer: false,
                colors,
            },
            0.0,
            vec![content],
        ))
    }

    fn body_node(&self) -> Node {
        let children = self.body.as_ref().map_or_else(Vec::new, |slot| slot());
        let layout = Layout {
            height: self.body_height,
            padding: Some(BODY_PADDING.into()),
            ..Layout::default()
        };
        if self.body_height.is_some() {
            // 复用滚动视口，正文中的焦点与拖动仍由场景派发。
            Node::component_with_children(
                "body",
                layout,
                MinecraftScrollView::new(Vec::new()).with_children(),
                self.gap,
                children,
            )
        } else {
            Node::column("body", layout, self.gap, children)
        }
    }

    fn footer_node(&self, colors: PanelColors) -> Option<Node> {
        let footer = self.footer.as_ref()?;
        Some(Node::component_with_children(
            "footer",
            Layout {
                padding: Some(Insets::new(12.0, 10.0 + BORDER, 12.0, 10.0)),
                ..Layout::default()
            },
            PanelBand {
                footer: true,
                colors,
            },
            0.0,
            vec![Node::row(
                "footer_content",
                Layout::default(),
                6.0,
                footer(),
            )],
        ))
    }
}

impl Component for MinecraftPanel {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let colors = cx.inherited::<MinecraftTheme>().map_or(
            PanelColors {
                background: BACKGROUND,
                surface: SURFACE,
                border: INK,
            },
            |theme| PanelColors {
                background: theme.background,
                surface: theme.surface,
                border: theme.border,
            },
        );
        let mut children = Vec::with_capacity(3);
        children.extend(self.header_node(colors));
        children.push(self.body_node());
        children.extend(self.footer_node(colors));
        Element::new(PanelSurface {
            colors,
            default_padding: cx.layout().padding.is_none(),
        })
        .with_children(0.0, children)
    }
}

#[derive(Clone, Copy)]
struct PanelColors {
    background: u32,
    surface: u32,
    border: u32,
}

struct PanelSurface {
    colors: PanelColors,
    default_padding: bool,
}

struct PanelLabel {
    text: Binding<String>,
    size: f32,
    color: u32,
}

impl Component for PanelLabel {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Label::new(self.text.clone(), self.size, self.color).into()
    }
}

impl ElementExt for PanelSurface {
    fn height(&self) -> f32 {
        0.0
    }

    fn border_frame(&self) -> Option<BorderFrame> {
        let frame = BorderFrame::new(self.colors.border, BorderEdges::ALL);
        // 显式内边距仍可覆盖面板的默认边框占位。
        Some(if self.default_padding {
            frame.with_insets()
        } else {
            frame
        })
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let border = self.colors.border;
        RectFrame::paint_framed_edges(
            out,
            bounds,
            [self.colors.surface; 3],
            border,
            (0.0, border),
            state.border_edges,
        );
    }
}

#[derive(Clone, Copy)]
struct PanelBand {
    footer: bool,
    colors: PanelColors,
}

impl Component for PanelBand {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for PanelBand {
    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        rect(
            out,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            self.colors.background,
        );
        let thickness = BORDER.min(bounds.height);
        let y = if self.footer {
            bounds.y
        } else {
            bounds.y + bounds.height - thickness
        };
        rect(
            out,
            bounds.x,
            y,
            bounds.width,
            thickness,
            self.colors.border,
        );
    }
}
