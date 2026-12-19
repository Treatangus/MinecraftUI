//! 在同一个场景中停靠应用栏、侧区和页面主体。

use std::rc::Rc;

use minecraftui_core::{
    Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    CrossAxisAlignment, Element, ElementExt, Insets, Layout, Length, Node, Rect, Signal,
    TextMetrics, VisualState,
};

use crate::{
    MinecraftScrollbarPlacement,
    minecraft_app::ShellSlot,
    minecraft_appbar::{MinecraftAppbar, MinecraftAppbarPosition},
    minecraft_main::MinecraftMain,
    minecraft_sidebar::MinecraftSidebar,
    ore_ui::rect,
    oreui_size::BORDER_WIDTH,
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

const DEFAULT_SIDE_WIDTH: f32 = 220.0;
const MIN_MAIN_WIDTH: f32 = 260.0;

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
    scrollbar_placement: MinecraftScrollbarPlacement,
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

    /// 配置主内容的滚动条位置，侧区使用各自的滚动策略。
    pub fn scrollbar_placement(mut self, placement: MinecraftScrollbarPlacement) -> Self {
        self.scrollbar_placement = placement;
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

    fn center(&self, bounded: bool, border: u32, cx: &mut ComponentContext<'_>) -> Node {
        let layout = Layout {
            height_rule: bounded.then_some(Length::Fill),
            border_edges: cx.layout().border_edges,
            ..Layout::default()
        };
        let mut columns = Vec::with_capacity(3);
        let mut start = self
            .start
            .as_ref()
            .map(|slot| Dock::new(slot(), self.start_width, cx));
        let mut end = self
            .end
            .as_ref()
            .map(|slot| Dock::new(slot(), self.end_width, cx));
        // 先测量两侧，再按正文所需空间决定是否折叠，避免按另一侧的默认宽度误判。
        if start
            .iter()
            .chain(&end)
            .any(|dock| dock.compact_width.is_some())
        {
            let budget = (cx.available_width() - MIN_MAIN_WIDTH).max(0.0);
            let mut excess = start.iter().chain(&end).map(|dock| dock.width).sum::<f32>() - budget;
            for dock in end.iter_mut().chain(&mut start) {
                if excess > 0.0
                    && let Some(compact) = dock.compact_width
                {
                    let saved = (dock.width - compact).max(0.0);
                    dock.width -= saved;
                    excess -= saved;
                }
            }
        }
        if let Some(dock) = start {
            columns.push(side("start", dock, layout, border));
        }
        let mut main = MinecraftMain::new().scrollbar_placement(self.scrollbar_placement);
        if let Some(slot) = &self.content {
            let slot = slot.clone();
            main = main.content(move || slot());
        }
        if let Some(offset) = &self.scroll_offset {
            main = main.bind_scroll_offset(offset.clone());
        }
        columns.push(Node::component("main", layout, main));
        if let Some(dock) = end {
            columns.push(side("end", dock, layout, border));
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
        children.push(self.center(bounded, colors.border, cx));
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

struct Dock {
    children: Vec<Node>,
    width: f32,
    compact_width: Option<f32>,
}

impl Dock {
    fn new(children: Vec<Node>, explicit: Option<f32>, cx: &ComponentContext<'_>) -> Self {
        let mut width = explicit.unwrap_or(DEFAULT_SIDE_WIDTH);
        let mut compact_width = None;
        if explicit.is_none()
            && let [only] = children.as_slice()
            && let Some(sidebar) = only.component_ref::<MinecraftSidebar>()
        {
            let scale = cx.font_size(1.0);
            compact_width = Some(sidebar.compact_width(scale));
            let layout = only.layout();
            if layout.width_rule == Some(Length::Auto) {
                let metrics = cx.inherited::<TextMetrics>().unwrap_or_default();
                width = sidebar.measured_width_at_scale(&metrics, scale);
                if let Some(max) = layout.max_width {
                    width = width.min(length(max));
                }
                if let Some(min) = layout.min_width {
                    width = width.max(length(min));
                }
            }
        }
        Self {
            children,
            width,
            compact_width,
        }
    }
}

fn side(id: &str, dock: Dock, layout: Layout, border: u32) -> Node {
    let mut children = dock.children;
    // 单个侧栏的外框由停靠区代画，保留调用者声明的边线和合并方式。
    let frame_layout = match children.as_slice() {
        [only] if only.is_component::<MinecraftSidebar>() => only.layout(),
        _ => layout,
    };
    if layout.has_bounded_height() && children.len() == 1 {
        let pane = children.pop().expect("停靠区只有一个子节点");
        children.push(pane.with_default_height(Length::Fill));
    }
    // 两条边界都包含在停靠区宽度内，主区和滚动内容无需重复描边。
    Node::component_with_children(
        id,
        Layout {
            width: Some(dock.width),
            border_edges: layout.border_edges & frame_layout.border_edges,
            border_collapse: frame_layout.border_collapse,
            ..layout
        },
        SideEdges(border),
        0.0,
        children,
    )
    .with_context(Rc::new(DockWidth(dock.width)))
}

/// 停靠区按外宽决定是否折叠，合并边框后释放的空间只分给内容。
pub(crate) struct DockWidth(pub(crate) f32);

/// 停靠区和独立侧栏共用两侧边线的绘制规则。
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

    fn border_frame(&self) -> Option<BorderFrame> {
        Some(BorderFrame::new(self.0, BorderEdges::HORIZONTAL).with_insets())
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let edge = BORDER_WIDTH.min(bounds.width * 0.5);
        for (side, x) in [
            (BorderEdges::LEFT, bounds.x),
            (BorderEdges::RIGHT, bounds.x + bounds.width - edge),
        ] {
            if state.border_edges.contains(side) {
                rect(out, x, bounds.y, edge, bounds.height, self.0);
            }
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
