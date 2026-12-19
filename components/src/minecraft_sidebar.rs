//! 可展开和折叠的导航侧栏，复用列表的输入、选择和绘制能力。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, BorderFrame, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    Insets, Label, Layout, Length, Node, Signal, TextMetrics, VisualState,
};

use crate::minecraft_layout::{DockWidth, SideEdges};
use crate::minecraft_list_item::SharedIconTrail;
use crate::ore_ui::rect;
use crate::oreui_size::{
    BORDER_WIDTH, DEFAULT_ICON_SIZE, GROUP_HEIGHT, LIST_INSET, valid_icon_size,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{
    MinecraftList, MinecraftListEvent, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftListStyle, MinecraftScrollView, MinecraftScrollbarPlacement,
};

type ChangeHandler = Rc<RefCell<dyn FnMut(MinecraftListEvent)>>;

/// 有稳定键和标题的一组导航项。所有组共用一个选中值。
pub struct MinecraftSidebarGroup {
    id: String,
    title: Binding<String>,
    items: Vec<MinecraftListItem>,
}

impl MinecraftSidebarGroup {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<Binding<String>>,
        items: Vec<MinecraftListItem>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            items,
        }
    }
}

/// 支持图标模式、分组和整体滚动的单选导航侧栏。
pub struct MinecraftSidebar {
    items: Vec<MinecraftListItem>,
    groups: Vec<MinecraftSidebarGroup>,
    compact: Binding<bool>,
    compact_labels: Binding<bool>,
    disabled: Binding<bool>,
    selection_style: MinecraftListSelectionStyle,
    style: MinecraftListStyle,
    icon_selection_trail: bool,
    icon_size: f32,
    selection: Option<Signal<String>>,
    viewport_height: Option<Binding<f32>>,
    scroll_offset: Option<Signal<f32>>,
    on_change: Option<ChangeHandler>,
}

impl MinecraftSidebar {
    /// 默认平面紧凑侧栏的宽度，包含方形图标行和两条边线。
    pub const COMPACT_WIDTH: f32 = MinecraftList::COMPACT_WIDTH + 2.0 * BORDER_WIDTH;

    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            groups: Vec::new(),
            compact: false.into(),
            compact_labels: false.into(),
            disabled: false.into(),
            selection_style: MinecraftListSelectionStyle::Fill,
            style: MinecraftListStyle::Flat,
            icon_selection_trail: false,
            icon_size: DEFAULT_ICON_SIZE,
            selection: None,
            viewport_height: None,
            scroll_offset: None,
            on_change: None,
        }
    }

    /// 声明位于各分组之前的导航项。
    pub fn items(mut self, items: Vec<MinecraftListItem>) -> Self {
        self.items = items;
        self
    }

    /// 分组键、条目选择值均需在侧栏内唯一。
    pub fn groups(mut self, groups: Vec<MinecraftSidebarGroup>) -> Self {
        self.groups = groups;
        self
    }

    /// 紧凑模式使用固定方形条目，并通过提示浮层显示名称。
    pub fn compact(mut self, compact: impl Into<Binding<bool>>) -> Self {
        self.compact = compact.into();
        self
    }

    /// 收起时在图标下方显示单行名称，完整名称仍用于悬停提示与无障碍朗读。
    pub fn compact_labels(mut self, visible: impl Into<Binding<bool>>) -> Self {
        self.compact_labels = visible.into();
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn selection_style(mut self, style: MinecraftListSelectionStyle) -> Self {
        self.selection_style = style;
        self
    }

    pub fn style(mut self, style: MinecraftListStyle) -> Self {
        self.style = style;
        self
    }

    /// 切换选中项时，在主图标边缘播放白色轨迹。
    pub fn icon_selection_trail(mut self, enabled: bool) -> Self {
        self.icon_selection_trail = enabled;
        self
    }

    /// 同时约束展开和折叠状态的导航图标及选中轨迹。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /// 计算含两侧边线的首选宽度，便于多个导航区共用同一停靠宽度。
    pub fn measured_width_at_scale(&self, metrics: &TextMetrics, font_scale: f32) -> f32 {
        let scale = if font_scale.is_finite() && font_scale > 0.0 {
            font_scale
        } else {
            1.0
        };
        if self.compact.get() {
            return self.compact_width(scale);
        }
        let items = self
            .items
            .iter()
            .chain(self.groups.iter().flat_map(|group| &group.items));
        let rows = items.map(|item| item.navigation_width(metrics, scale, self.icon_size));
        let headings = self.groups.iter().map(|group| {
            let size = 14.0 * scale;
            let width = metrics
                .measure(&group.title.get(), size, f32::INFINITY)
                .width();
            2.0 * LIST_INSET + width.ceil()
        });
        let inner = rows
            .chain(headings)
            .fold(MinecraftList::COMPACT_WIDTH, f32::max);
        inner + self.horizontal_insets()
    }

    fn horizontal_insets(&self) -> f32 {
        2.0 * (BORDER_WIDTH + self.style.row_gap())
    }

    pub(crate) fn compact_width(&self, scale: f32) -> f32 {
        MinecraftListItem::compact_item_height(
            self.icon_size,
            scale,
            self.style == MinecraftListStyle::Raised,
            self.compact_labels.get(),
        ) + self.horizontal_insets()
    }

    pub fn bind_selection(mut self, selection: Signal<String>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// 限制侧栏高度并启用独立滚动。不设置时按条目自然伸展。
    pub fn viewport_height(mut self, height: impl Into<Binding<f32>>) -> Self {
        self.viewport_height = Some(height.into());
        self
    }

    pub fn bind_scroll_offset(mut self, offset: Signal<f32>) -> Self {
        self.scroll_offset = Some(offset);
        self
    }

    /// 激活条目时提交选择并通知应用，事件包括输入来源。
    pub fn on_change(mut self, callback: impl FnMut(MinecraftListEvent) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    fn list(
        &self,
        items: &[MinecraftListItem],
        selection: &Signal<String>,
        compact: bool,
        trail: Option<&SharedIconTrail>,
        after_heading: bool,
    ) -> Node {
        let labels = compact && self.compact_labels.get();
        let items = items
            .iter()
            .cloned()
            .map(|item| item.with_sidebar_options(trail.cloned(), labels))
            .collect();
        let mut list = MinecraftList::new(items)
            .style(self.style)
            .icon_size(self.icon_size)
            .show_radio(false)
            .compact(compact)
            .navigation(after_heading)
            .selection_style(self.selection_style)
            .disabled(self.disabled.clone())
            .bind_single(selection.clone());
        if let Some(callback) = self.on_change.clone() {
            list = list.on_change(move |event| callback.borrow_mut()(event));
        }
        Node::component("items", Layout::default(), list)
    }
}

impl Default for MinecraftSidebar {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
struct SidebarState {
    local_selection: Option<Signal<String>>,
    trail: Option<SharedIconTrail>,
}

impl Component for MinecraftSidebar {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let layout = cx.layout();
        let bounded = layout.has_bounded_height();
        let dock = cx.inherited::<DockWidth>();
        let docked = dock.is_some();
        let narrow_dock = dock.is_some_and(|dock| {
            let compact_width = self.compact_width(cx.font_size(1.0));
            dock.0 <= compact_width || cx.available_width() <= compact_width - 2.0 * BORDER_WIDTH
        });
        let font_size = cx.font_size(14.0);
        // 只有显式请求自动宽度才遍历导航文本，固定宽度和填充布局无需字形测量。
        let intrinsic_width = (!docked && layout.width_rule == Some(Length::Auto)).then(|| {
            let metrics = cx.inherited::<TextMetrics>().unwrap_or_default();
            // 自动宽度由布局器另加实际保留的边框和用户内边距。
            self.measured_width_at_scale(&metrics, cx.font_size(1.0)) - 2.0 * BORDER_WIDTH
        });
        let theme = cx.inherited::<MinecraftTheme>();
        let colors = theme.as_deref().unwrap_or(&ORE_COLORS);
        let state = cx.state(SidebarState::default);
        let selection = self.selection.clone().unwrap_or_else(|| {
            state
                .local_selection
                .get_or_insert_with(|| Signal::new(String::new()))
                .clone()
        });
        let trail = if self.icon_selection_trail {
            let trail = state.trail.get_or_insert_with(SharedIconTrail::default);
            let key = selection.get();
            let active = !self.disabled.get()
                && self
                    .items
                    .iter()
                    .chain(self.groups.iter().flat_map(|group| &group.items))
                    .any(|item| item.value() == key && item.has_enabled_leading_icon());
            // 让展开、收起及不同组共用一次选中变化。
            trail.borrow_mut().select(active.then_some(key.as_str()));
            Some(trail.clone())
        } else {
            state.trail = None;
            None
        };
        let compact = narrow_dock || self.compact.get();
        let raised = self.style == MinecraftListStyle::Raised;
        let inset = self.style.row_gap();
        // 立体模式收起标题后用两倍行距分组，首组上方只保留正常边距。
        let section_gap = if compact { 2.0 * inset } else { 0.0 };
        let height = self.viewport_height.as_ref().map(Binding::get);
        let scrolling = height.is_some() || bounded || layout.max_height.is_some();
        let mut sections = Vec::with_capacity(1 + self.groups.len());
        if !self.items.is_empty() {
            sections.push(self.list(&self.items, &selection, compact, trail.as_ref(), false));
        }
        for group in &self.groups {
            let mut children = Vec::with_capacity(2);
            if !compact || !raised {
                children.push(Node::component(
                    "heading",
                    Layout::default(),
                    GroupHeading {
                        title: (!compact).then(|| group.title.clone()),
                        font_size,
                        text: colors.text_secondary,
                        divider: (!raised).then_some([colors.group_dark, colors.group_light]),
                    },
                ));
            }
            children.push(self.list(&group.items, &selection, compact, trail.as_ref(), !raised));
            sections.push(Node::column(
                format!("group:{}", group.id),
                Layout::default(),
                0.0,
                children,
            ));
        }

        // 滚动导航和固定设置入口共用四边留白，紧凑时图标行仍为正方形。
        let pane_layout = Layout {
            padding: Some(inset.into()),
            ..Layout::default()
        };
        let pane = if scrolling {
            let mut scroll = MinecraftScrollView::new(Vec::new())
                .with_children()
                .scrollbar_placement(MinecraftScrollbarPlacement::OverlayWithTrack);
            if let Some(offset) = &self.scroll_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            // 有限高度时填满剩余区域，仅指定上限时允许短列表收缩。
            let rule = if bounded { Length::Fill } else { Length::Auto };
            Node::component_with_children(
                "pane",
                Layout {
                    height,
                    height_rule: height.is_none().then_some(rule),
                    max_height: layout.max_height,
                    ..pane_layout
                },
                scroll,
                section_gap,
                sections,
            )
        } else {
            Node::column("pane", pane_layout, section_gap, sections)
        };
        // 停靠区域统一持有边线，独立侧栏将框线交给当前节点参与合并。
        let surface = SidebarSurface {
            fill: colors.surface,
            edges: (!docked).then_some(SideEdges(colors.border)),
            intrinsic_width,
        };
        let element = Element::new(surface).with_children(0.0, vec![pane]);
        if let Some(trail) = trail {
            element.with_animation(move |now| trail.borrow_mut().advance(now))
        } else {
            element
        }
    }
}

struct SidebarSurface {
    fill: u32,
    edges: Option<SideEdges>,
    intrinsic_width: Option<f32>,
}

impl ElementExt for SidebarSurface {
    fn height(&self) -> f32 {
        0.0
    }

    fn intrinsic_width(&self) -> Option<f32> {
        self.intrinsic_width
    }

    fn border_frame(&self) -> Option<BorderFrame> {
        self.edges?.border_frame()
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        rect(
            out,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            self.fill,
        );
        if let Some(edges) = self.edges {
            edges.paint(bounds, padding, state, out);
        }
    }
}

#[derive(Clone)]
struct GroupHeading {
    title: Option<Binding<String>>,
    font_size: f32,
    text: u32,
    divider: Option<[u32; 2]>,
}

impl Component for GroupHeading {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for GroupHeading {
    fn height(&self) -> f32 {
        if self.title.is_some() {
            GROUP_HEIGHT.max(self.font_size * 1.4 + 12.0)
        } else {
            12.0
        }
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        if let Some(title) = &self.title {
            let area = Insets::new(LIST_INSET, 4.0, LIST_INSET, 2.0 * BORDER_WIDTH).apply(bounds);
            Label::paint_text(out, &title.get(), area, self.font_size, self.text, false);
        }
        let Some([dark, light]) = self.divider else {
            return;
        };
        let edge = BORDER_WIDTH.min(bounds.height * 0.5);
        let y = bounds.y + bounds.height - 2.0 * edge;
        rect(out, bounds.x, y, bounds.width, edge, dark);
        rect(out, bounds.x, y + edge, bounds.width, edge, light);
    }
}
