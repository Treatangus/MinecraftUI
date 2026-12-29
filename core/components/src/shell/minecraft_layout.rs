/*! 在同一个场景中停靠应用栏、侧区和页面主体。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    CrossAxisAlignment, Element, ElementExt, Insets, Layout, Length, Node, Rect, Signal,
    TextMetrics, VisualState,
};

use crate::{
    MinecraftScrollbarPlacement,
    minecraft_app_bar::{MinecraftAppBar, MinecraftAppBarPosition},
    minecraft_main::MinecraftMain,
    minecraft_sidebar::MinecraftSidebar,
    ore_ui::rect,
    oreui_size::BORDER_WIDTH,
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

/** 未指定时的侧栏宽度。 */
const DEFAULT_SIDE_WIDTH: f32 = 220.0;
/** 保留侧栏时主内容所需的最小宽度。 */
const MIN_MAIN_WIDTH: f32 = 260.0;

/** 用子布局组织顶部、底部、侧栏和中间的主内容。 */
#[derive(Default)]
pub struct MinecraftLayout {
    /** 顶部固定区域的内容。 */
    top: Option<crate::NodeContent>,
    /** 底部固定区域的内容。 */
    bottom: Option<crate::NodeContent>,
    /** 停靠在起始侧的子内容。 */
    start: Option<crate::NodeContent>,
    /** 停靠在结束侧的子内容。 */
    end: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 起始侧停靠区域宽度。 */
    start_width: Option<f32>,
    /** 结束侧停靠区域宽度。 */
    end_width: Option<f32>,
    /** 顶部区域高度。 */
    top_height: Option<f32>,
    /** 底部区域高度。 */
    bottom_height: Option<f32>,
    /** 视口的逻辑高度。 */
    viewport_height: Option<Binding<f32>>,
    /** 与宿主同步的逻辑滚动偏移。 */
    scroll_offset: Option<Signal<f32>>,
    /** 滚动条是否覆盖正文或额外占用宽度。 */
    scrollbar_placement: MinecraftScrollbarPlacement,
    /** 由当前布局管理的应用栏及局部身份。 */
    app_bars: Vec<(String, MinecraftAppBar)>,
}

impl MinecraftLayout {
    /** 创建没有任何停靠区域的布局。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 声明布局顶部的额外区域。 */
    pub fn top(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.top = Some(Rc::new(compose));
        self
    }

    /** 声明布局底部的额外区域。 */
    pub fn bottom(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.bottom = Some(Rc::new(compose));
        self
    }

    /** 声明主内容左侧的区域。 */
    pub fn start(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.start = Some(Rc::new(compose));
        self
    }

    /** 声明主内容右侧的区域。 */
    pub fn end(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.end = Some(Rc::new(compose));
        self
    }

    /** 设置左侧区域宽度，默认 220 逻辑像素。 */
    pub fn start_width(mut self, width: f32) -> Self {
        self.start_width = Some(length(width));
        self
    }

    /** 设置右侧区域宽度，默认 220 逻辑像素。 */
    pub fn end_width(mut self, width: f32) -> Self {
        self.end_width = Some(length(width));
        self
    }

    /** 固定顶部高度，未设置时采用子内容的自然高度。 */
    pub fn top_height(mut self, height: f32) -> Self {
        self.top_height = Some(length(height));
        self
    }

    /** 固定底部高度，未设置时采用子内容的自然高度。 */
    pub fn bottom_height(mut self, height: f32) -> Self {
        self.bottom_height = Some(length(height));
        self
    }

    /** 设置当前视口高度，主体使用扣除停靠区域后的空间独立滚动。 */
    pub fn viewport_height(mut self, height: impl Into<Binding<f32>>) -> Self {
        self.viewport_height = Some(height.into());
        self
    }

    /** 控制主内容滚动位置，侧区的滚动位置独立。 */
    pub fn bind_scroll_offset(mut self, offset: impl Into<Signal<f32>>) -> Self {
        self.scroll_offset = Some(offset.into());
        self
    }

    /** 配置主内容的滚动条位置，侧区使用各自的滚动策略。 */
    pub fn scrollbar_placement(mut self, placement: MinecraftScrollbarPlacement) -> Self {
        self.scrollbar_placement = placement;
        self
    }

    /** 追加一条由布局管理的应用栏，位置和顺序由应用栏声明。 */
    #[track_caller]
    pub fn app_bar(mut self, bar: MinecraftAppBar) -> Self {
        self.push_bar(bar);
        self
    }

    /** 按声明位置记录一条布局管理的应用栏。 */
    #[track_caller]
    pub(crate) fn push_bar(&mut self, bar: MinecraftAppBar) {
        crate::append_child(&mut self.app_bars, bar);
    }

    /** 声明中间主内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 为两侧停靠区和中间主内容分配可用空间。 */
    fn center(&self, bounded: bool, border: u32, context: &mut ComponentContext<'_>) -> Node {
        let layout = Layout {
            height_rule: bounded.then_some(Length::Fill),
            border_edges: context.layout().border_edges,
            ..Layout::default()
        };
        let mut columns = Vec::with_capacity(3);
        let mut start = self
            .start
            .as_ref()
            .map(|slot| Dock::new(slot(), self.start_width, context));
        let mut end = self
            .end
            .as_ref()
            .map(|slot| Dock::new(slot(), self.end_width, context));
        /* 先测量两侧，再按正文所需空间决定是否折叠，避免按另一侧的默认宽度误判。 */
        if start
            .iter()
            .chain(&end)
            .any(|dock| dock.compact_width.is_some())
        {
            let budget = (context.available_width() - MIN_MAIN_WIDTH).max(0.0);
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
    /** 将应用布局的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut app_bars: Vec<_> = self.app_bars.iter().collect();
        app_bars.sort_by_key(|(_, bar)| bar.layout_order());
        let height = self
            .viewport_height
            .as_ref()
            .map(|height| length(height.get()));
        let bounded = height.is_some() || context.layout().has_bounded_height();
        let mut children = Vec::with_capacity(app_bars.len() + 3);
        for (id, bar) in &app_bars {
            if bar.is_fixed() && bar.layout_position() == MinecraftAppBarPosition::Top {
                children.push(bar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        if let Some(slot) = &self.top {
            children.push(band("top", self.top_height, slot()));
        }
        for (id, bar) in &app_bars {
            if !bar.is_fixed() && bar.layout_position() == MinecraftAppBarPosition::Top {
                children.push(bar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        let inherited = context.inherited::<MinecraftTheme>();
        let colors = inherited.as_deref().unwrap_or(&ORE_COLORS);
        children.push(self.center(bounded, colors.border, context));
        for (id, bar) in app_bars {
            if bar.layout_position() == MinecraftAppBarPosition::Bottom {
                children.push(bar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        if let Some(slot) = &self.bottom {
            children.push(band("bottom", self.bottom_height, slot()));
        }
        /* 旧的响应式视口入口同样交给布局器分配剩余高度，避免重复扣除顶栏。 */
        if let Some(height) = height {
            children = vec![band("viewport", Some(height), children)];
        }
        Element::new(Rect::new(0.0).with_fill(colors.background)).with_children(0.0, children)
    }
}

/** 构建布局顶部或底部的横向区域。 */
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

/** 主内容两侧的停靠节点及其宽度约束。 */
struct Dock {
    /** 按显示顺序排列的子节点。 */
    children: Vec<Node>,
    /** 布局使用的逻辑宽度。 */
    width: f32,
    /** 停靠区收起时需要的宽度。 */
    compact_width: Option<f32>,
}

impl Dock {
    /** 结合显式宽度与子节点测量结果建立停靠区。 */
    fn new(children: Vec<Node>, explicit: Option<f32>, context: &ComponentContext<'_>) -> Self {
        let mut width = explicit.unwrap_or(DEFAULT_SIDE_WIDTH);
        let mut compact_width = None;
        if explicit.is_none()
            && let [only] = children.as_slice()
            && let Some(sidebar) = only.component_ref::<MinecraftSidebar>()
        {
            let scale = context.font_size(1.0);
            compact_width = Some(sidebar.compact_width(scale));
            let layout = only.layout();
            if layout.width_rule == Some(Length::Auto) {
                let metrics = context.inherited::<TextMetrics>().unwrap_or_default();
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

/** 组合停靠区域内容并处理单个侧栏的外框。 */
fn side(id: &str, dock: Dock, layout: Layout, border: u32) -> Node {
    let mut children = dock.children;
    /* 单个侧栏的外框由停靠区代画，保留调用者声明的边线和合并方式。 */
    let frame_layout = match children.as_slice() {
        [only] if only.is_component::<MinecraftSidebar>() => only.layout(),
        _ => layout,
    };
    if layout.has_bounded_height() && children.len() == 1 {
        let pane = children.pop().expect("停靠区只有一个子节点");
        children.push(pane.with_default_height(Length::Fill));
    }
    /* 两条边界都包含在停靠区宽度内，主区和滚动内容无需重复描边。 */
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

/** 停靠区按外宽决定是否折叠，合并边框后释放的空间只分给内容。 */
pub(crate) struct DockWidth(/** 侧栏在窗口中占据的逻辑宽度。 */ pub(crate) f32);

/** 停靠区和独立侧栏共用两侧边线的绘制规则。 */
#[derive(Clone, Copy)]
pub(crate) struct SideEdges(/** 布局左右边线使用的绘制颜色。 */ pub(crate) u32);

impl Component for SideEdges {
    /** 为停靠侧栏创建边线绘制元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for SideEdges {
    /** 侧栏边线跟随停靠区域的实际高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 提供参与相邻边框合并的边缘信息。 */
    fn border_frame(&self) -> Option<BorderFrame> {
        Some(BorderFrame::new(self.0, BorderEdges::HORIZONTAL).with_insets())
    }

    /** 沿停靠区域绘制侧栏边线。 */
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

/** 把尺寸规范为有限且非负的长度。 */
fn length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
