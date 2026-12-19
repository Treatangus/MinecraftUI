//! 支持页面顶部和底部停靠的应用栏。

use std::rc::Rc;

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Layout,
    Node, TextMetrics, VisualState,
};

use crate::{
    minecraft_app::ShellSlot,
    minecraft_appbar_button::AppbarActionHeight,
    minecraft_header::{BarLabel, HEADER_FACE, bar_slot},
    ore_ui::rect,
};

const BAR_HEIGHT: f32 = 40.0;
const BOTTOM_EDGE: f32 = 3.0;
const SEPARATOR: f32 = 1.0;
const TITLE_SIZE: f32 = 16.0;
const TITLE_PADDING: f32 = 12.0;
const SIDE_WIDTH: f32 = 84.0;

/// 应用栏的纵向停靠边。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftAppbarPosition {
    #[default]
    Top,
    Bottom,
}

/// 显示页面标题及其左右操作，可由布局统一排序与停靠。
#[derive(Clone)]
pub struct MinecraftAppbar {
    title: Option<Binding<String>>,
    height: f32,
    position: MinecraftAppbarPosition,
    fixed: bool,
    order: i32,
    leading: Option<ShellSlot>,
    left: Option<ShellSlot>,
    content: Option<ShellSlot>,
    right: Option<ShellSlot>,
    leading_width: Option<f32>,
    left_width: Option<f32>,
    right_width: Option<f32>,
}

impl Default for MinecraftAppbar {
    fn default() -> Self {
        Self {
            title: None,
            height: BAR_HEIGHT,
            position: MinecraftAppbarPosition::Top,
            fixed: true,
            order: 0,
            leading: None,
            left: None,
            content: None,
            right: None,
            leading_width: None,
            left_width: None,
            right_width: None,
        }
    }
}

impl MinecraftAppbar {
    /// 创建默认固定在顶部、高 40 逻辑像素的应用栏。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置左侧响应式标题。
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 设置应用栏所占逻辑高度。
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 0.0 {
            self.height = height;
        }
        self
    }

    /// 操作区扣除底边后的净高度，也用于计算方形图标按钮的宽度。
    pub fn action_height(&self) -> f32 {
        (self.height - BOTTOM_EDGE - SEPARATOR).max(0.0)
    }

    /// 设置由 `MinecraftLayout` 处理的停靠边。
    pub fn position(mut self, position: MinecraftAppbarPosition) -> Self {
        self.position = position;
        self
    }

    /// 将该栏标记为固定停靠；置于普通容器时按声明顺序排布。
    pub fn fixed(mut self, fixed: bool) -> Self {
        self.fixed = fixed;
        self
    }

    /// 设置多条应用栏在同一边的排序。
    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    /// 在标题之前放置导航等前置操作。
    pub fn leading(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.leading = Some(Rc::new(compose));
        self
    }

    /// 在标题之后放置左侧操作。
    pub fn left(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.left = Some(Rc::new(compose));
        self
    }

    /// 声明应用栏中央内容。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 声明应用栏右侧操作。
    pub fn right(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.right = Some(Rc::new(compose));
        self
    }

    /// 设置前置操作区的宽度，默认等于应用栏的可用高度。
    pub fn leading_width(mut self, width: f32) -> Self {
        self.leading_width = valid_width(width);
        self
    }

    /// 设置左侧额外操作区宽度，标题独立测量。
    pub fn left_width(mut self, width: f32) -> Self {
        self.left_width = valid_width(width);
        self
    }

    /// 设置右侧操作区宽度，默认 84 逻辑像素。
    pub fn right_width(mut self, width: f32) -> Self {
        self.right_width = valid_width(width);
        self
    }

    /// 使用应用栏声明的高度创建节点。
    pub fn into_node(mut self, id: impl Into<String>, mut layout: Layout) -> Node {
        let height = *layout.height.get_or_insert(self.height);
        self = self.height(height);
        Node::component(id, layout, self)
    }

    pub(crate) fn is_fixed(&self) -> bool {
        self.fixed
    }
    pub(crate) fn layout_order(&self) -> i32 {
        self.order
    }
    pub(crate) fn layout_position(&self) -> MinecraftAppbarPosition {
        self.position
    }

    fn title_node(&self, cx: &ComponentContext<'_>, height: f32) -> Option<Node> {
        let title = self.title.as_ref()?.get();
        if title.is_empty() {
            return None;
        }
        // 向上取整并留出误差余量，避免恰好等宽时被单行标签提前截断。
        let size = cx.font_size(TITLE_SIZE).min(height);
        let metrics = cx.inherited::<TextMetrics>();
        let width = TextMetrics::measure_with(metrics.as_deref(), &title, size, f32::INFINITY)
            .width()
            .ceil()
            + 1.0;
        Some(Node::component(
            "title",
            Layout {
                width: Some(width + 2.0 * TITLE_PADDING),
                padding: Some(Insets::new(TITLE_PADDING, 0.0, TITLE_PADDING, 0.0)),
                ..Layout::default()
            },
            BarLabel::new(title.into(), size, height),
        ))
    }
}

impl Component for MinecraftAppbar {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let height = self.action_height();
        let mut children = Vec::with_capacity(5);
        if let Some(leading) = &self.leading {
            children.push(bar_slot(
                "leading",
                Some(self.leading_width.unwrap_or(height)),
                height,
                0.0,
                Some(leading),
            ));
        }
        children.extend(self.title_node(cx, height));
        if self.left.is_some() {
            let width = self.left_width.unwrap_or(SIDE_WIDTH);
            children.push(bar_slot(
                "left",
                Some(width),
                height,
                0.0,
                self.left.as_ref(),
            ));
        }
        children.push(bar_slot("center", None, height, 8.0, self.content.as_ref()));
        if self.right.is_some() {
            let width = self.right_width.unwrap_or(SIDE_WIDTH);
            children.push(bar_slot(
                "right",
                Some(width),
                height,
                0.0,
                self.right.as_ref(),
            ));
        }
        // 槽内按钮的默认高度贴合底边，同时保留独立使用时的默认尺寸。
        let content = Node::row("bar", Layout::default(), 0.0, children)
            .with_context(Rc::new(AppbarActionHeight(height)));
        Element::new(AppbarSurface(self.height)).with_children(0.0, vec![content])
    }
}

fn valid_width(width: f32) -> Option<f32> {
    (width.is_finite() && width >= 0.0).then_some(width)
}

struct AppbarSurface(f32);

impl ElementExt for AppbarSurface {
    fn height(&self) -> f32 {
        self.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let edge = BOTTOM_EDGE.min(bounds.height);
        let height = bounds.height - edge;
        rect(out, bounds.x, bounds.y, bounds.width, height, HEADER_FACE);
        rect(
            out,
            bounds.x,
            bounds.y + height,
            bounds.width,
            edge,
            0xffb1b2b5,
        );
        let line = SEPARATOR.min(height);
        rect(
            out,
            bounds.x,
            bounds.y + height - line,
            bounds.width,
            line,
            0xffa1a3a5,
        );
    }
}
