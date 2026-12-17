//! 在同一个场景中停靠应用栏、侧区和页面主体。

use std::rc::Rc;

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, CrossAxisAlignment, Element, ElementExt,
    Insets, Layout, Length, Node, Rect, Signal, VisualState,
};

use crate::{
    minecraft_app::ShellSlot,
    minecraft_appbar::{MinecraftAppbar, MinecraftAppbarPosition},
    minecraft_main::MinecraftMain,
    minecraft_sidebar::MinecraftSidebar,
    ore_ui::rect,
    oreui_size::BORDER_WIDTH,
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

/// 用子布局组织顶部、底部、侧栏和中间的主内容。
#[derive(Default)]
pub struct MinecraftLayout {
    top: Option<ShellSlot>,
    bottom: Option<ShellSlot>,
    start: Option<ShellSlot>,
    end: Option<ShellSlot>,
    content: Option<ShellSlot>,
    start_width: Option<f32>,
    end_width: Option<f32>,
    top_height: Option<f32>,
    bottom_height: Option<f32>,
    viewport_height: Option<Binding<f32>>,
    scroll_offset: Option<Signal<f32>>,
    appbars: Vec<(String, MinecraftAppbar)>,
}

impl MinecraftLayout {
    /// 创建没有任何停靠区域的布局。
    pub fn new() -> Self {
        Self::default()
    }

    /// 声明布局顶部的额外区域。
    pub fn top(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.top = Some(Rc::new(compose));
        self
    }

    /// 声明布局底部的额外区域。
    pub fn bottom(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.bottom = Some(Rc::new(compose));
        self
    }

    /// 声明主内容左侧的区域。
    pub fn start(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.start = Some(Rc::new(compose));
        self
    }

    /// 声明主内容右侧的区域。
    pub fn end(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.end = Some(Rc::new(compose));
        self
    }

    /// 设置左侧区域宽度，默认 220 逻辑像素。
    pub fn start_width(mut self, width: f32) -> Self {
        self.start_width = Some(length(width));
        self
    }

    /// 设置右侧区域宽度，默认 220 逻辑像素。
    pub fn end_width(mut self, width: f32) -> Self {
        self.end_width = Some(length(width));
        self
    }

    /// 固定顶部高度，未设置时采用插槽内容的自然高度。
    pub fn top_height(mut self, height: f32) -> Self {
        self.top_height = Some(length(height));
        self
    }

    /// 固定底部高度，未设置时采用插槽内容的自然高度。
    pub fn bottom_height(mut self, height: f32) -> Self {
        self.bottom_height = Some(length(height));
        self
    }

    /// 设置当前视口高度，主体使用扣除停靠区域后的空间独立滚动。
    pub fn viewport_height(mut self, height: impl Into<Binding<f32>>) -> Self {
        self.viewport_height = Some(height.into());
        self
    }

    /// 控制主内容滚动位置，侧区的滚动位置独立。
    pub fn bind_scroll_offset(mut self, offset: Signal<f32>) -> Self {
        self.scroll_offset = Some(offset);
        self
    }

    /// 声明布局管理的一条应用栏，位置和顺序来自该栏自身。
    pub fn appbar(mut self, id: impl Into<String>, appbar: MinecraftAppbar) -> Self {
        let id = id.into();
        assert!(
            self.appbars.iter().all(|(existing, _)| *existing != id),
            "应用栏 ID 重复：{id:?}"
        );
        self.appbars.push((id, appbar));
        self
    }

    /// 声明中间主内容。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    fn center(&self, bounded: bool, border: u32, width: f32) -> Node {
        let layout = Layout {
            height_rule: bounded.then_some(Length::Fill),
            ..Layout::default()
        };
        let mut columns = Vec::with_capacity(3);
        if let Some(slot) = &self.start {
            let children = slot();
            let remaining = width
                - self
                    .end
                    .as_ref()
                    .map_or(0.0, |_| self.end_width.unwrap_or(220.0));
            let preferred = side_width(self.start_width, remaining, &children);
            columns.push(side("start", preferred, layout, border, children));
        }
        let mut main = MinecraftMain::new();
        if let Some(slot) = &self.content {
            let slot = slot.clone();
            main = main.content(move || slot());
        }
        if let Some(offset) = &self.scroll_offset {
            main = main.bind_scroll_offset(offset.clone());
        }
        columns.push(Node::component("main", layout, main));
        if let Some(slot) = &self.end {
            let children = slot();
            let remaining = width
                - if self.start.is_some() {
                    columns[0].layout().width.unwrap_or_default()
                } else {
                    0.0
                };
            let preferred = side_width(self.end_width, remaining, &children);
            columns.push(side("end", preferred, layout, border, children));
        }
        Node::row(
            "body",
            Layout {
                align: CrossAxisAlignment::Stretch,
                ..layout
            },
            0.0,
            columns,
        )
    }
}

impl Component for MinecraftLayout {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut appbars: Vec<_> = self.appbars.iter().collect();
        appbars.sort_by_key(|(_, appbar)| appbar.layout_order());
        let height = self
            .viewport_height
            .as_ref()
            .map(|height| length(height.get()));
        let bounded = height.is_some() || cx.layout().has_bounded_height();
        let mut children = Vec::with_capacity(appbars.len() + 3);
        for (id, appbar) in &appbars {
            if appbar.is_fixed() && appbar.layout_position() == MinecraftAppbarPosition::Top {
                children.push(appbar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        if let Some(slot) = &self.top {
            children.push(band("top", self.top_height, slot()));
        }
        for (id, appbar) in &appbars {
            if !appbar.is_fixed() && appbar.layout_position() == MinecraftAppbarPosition::Top {
                children.push(appbar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        let inherited = cx.inherited::<MinecraftTheme>();
        let colors = inherited.as_deref().unwrap_or(&ORE_COLORS);
        let responsive = self.start.is_some() && self.start_width.is_none()
            || self.end.is_some() && self.end_width.is_none();
        let width = if responsive {
            cx.available_width()
        } else {
            0.0
        };
        children.push(self.center(bounded, colors.border, width));
        for (id, appbar) in appbars {
            if appbar.layout_position() == MinecraftAppbarPosition::Bottom {
                children.push(appbar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        if let Some(slot) = &self.bottom {
            children.push(band("bottom", self.bottom_height, slot()));
        }
        // 旧的响应式视口入口同样交给布局器分配剩余高度，避免重复扣除顶栏。
        if let Some(height) = height {
            children = vec![band("viewport", Some(height), children)];
        }
        Element::new(Rect::new(0.0).with_fill(colors.background)).with_children(0.0, children)
    }
}

fn band(id: &str, height: Option<f32>, children: Vec<Node>) -> Node {
    Node::column(
        id,
        Layout {
            height,
            ..Layout::default()
        },
        0.0,
        children,
    )
}

fn side_width(explicit: Option<f32>, available: f32, children: &[Node]) -> Option<f32> {
    if explicit.is_none()
        && available < 220.0 + 260.0
        && matches!(children, [only] if only.is_component::<MinecraftSidebar>())
    {
        Some(MinecraftSidebar::COMPACT_WIDTH)
    } else {
        explicit
    }
}

fn side(
    id: &str,
    width: Option<f32>,
    layout: Layout,
    border: u32,
    mut children: Vec<Node>,
) -> Node {
    if layout.has_bounded_height() && children.len() == 1 {
        let pane = children.pop().expect("停靠区只有一个子节点");
        children.push(pane.with_default_height(Length::Fill));
    }
    // 两条边界都包含在停靠区宽度内，主区和滚动内容无需重复描边。
    Node::component_with_children(
        id,
        Layout {
            width: Some(width.unwrap_or(220.0)),
            padding: Some(Insets::new(BORDER_WIDTH, 0.0, BORDER_WIDTH, 0.0)),
            ..layout
        },
        SideEdges(border),
        0.0,
        children,
    )
    .with_context(Rc::new(SideEdges(border)))
}

/// 停靠区域同时提供边界上下文，独立侧栏复用相同绘制规则。
#[derive(Clone, Copy)]
pub(crate) struct SideEdges(pub(crate) u32);

impl Component for SideEdges {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for SideEdges {
    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let edge = BORDER_WIDTH.min(bounds.width * 0.5);
        for x in [bounds.x, bounds.x + bounds.width - edge] {
            rect(out, x, bounds.y, edge, bounds.height, self.0);
        }
    }
}

fn length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
