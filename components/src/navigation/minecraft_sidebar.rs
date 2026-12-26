/*! 可展开和折叠的导航侧栏，复用列表的输入、选择和绘制能力。 */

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
    Density, MinecraftList, MinecraftListEvent, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftListStyle, MinecraftScrollView, MinecraftScrollbarPlacement,
};

/** 有稳定键和标题的一组导航项。所有组共用一个选中值。 */
pub struct MinecraftSidebarGroup {
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 标题文案。 */
    title: Binding<String>,
    /** 按声明顺序排列的项目。 */
    items: Vec<MinecraftListItem>,
}

impl MinecraftSidebarGroup {
    /** 以稳定的业务标识创建侧栏分组。 */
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

/** 仅定义侧栏显示哪些内容，行内留白另由 Density 控制。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum MinecraftSidebarDisplayMode {
    /** 展开显示图标和标签。 */
    #[default]
    Expanded,
    /** 紧凑显示图标。 */
    IconOnly,
    /** 在紧凑模式中同时显示图标与标签。 */
    IconWithLabel,
    /** 根据当前配置自动选择。 */
    Auto,
}

/** 支持图标模式、分组和整体滚动的单选导航侧栏。 */
pub struct MinecraftSidebar {
    /** 按声明顺序排列的项目。 */
    items: Vec<MinecraftListItem>,
    /** 已声明的分组集合。 */
    groups: Vec<MinecraftSidebarGroup>,
    /** 侧边栏图标与标签的展示模式。 */
    display_mode: Option<Binding<MinecraftSidebarDisplayMode>>,
    /** 影响高度和留白的密度配置。 */
    density: Option<Density>,
    /** 头部区域的内容。 */
    header: Option<crate::NodeContent>,
    /** 底部区域的内容。 */
    footer: Option<crate::NodeContent>,
    /** 是否采用紧凑布局。 */
    compact: Binding<bool>,
    /** 紧凑侧边栏是否显示短标签。 */
    compact_labels: Binding<bool>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 选中项的标记方式。 */
    selection_style: MinecraftListSelectionStyle,
    /** 当前使用的样式。 */
    style: MinecraftListStyle,
    /** 是否在选中图标变化时绘制过渡轨迹。 */
    icon_selection_trail: bool,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 当前选中的业务项。 */
    selection: Option<Signal<String>>,
    /** 视口的逻辑高度。 */
    viewport_height: Option<Binding<f32>>,
    /** 与宿主同步的逻辑滚动偏移。 */
    scroll_offset: Option<Signal<f32>>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::EventHandler<MinecraftListEvent>>,
    /** 侧栏切换选中项后的列表事件。 */
    on_change: Option<crate::EventHandler<MinecraftListEvent>>,
}

impl MinecraftSidebar {
    /** 默认平面紧凑侧栏的宽度，包含方形图标行和两条边线。 */
    pub const COMPACT_WIDTH: f32 = MinecraftList::COMPACT_WIDTH + 2.0 * BORDER_WIDTH;

    /** 创建侧边栏。 */
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            groups: Vec::new(),
            display_mode: None,
            density: None,
            header: None,
            footer: None,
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
            on_activate: None,
            on_change: None,
        }
    }

    /** 选择侧栏项目的展示模式。 */
    pub fn display_mode(
        mut self,
        display_mode: impl Into<Binding<MinecraftSidebarDisplayMode>>,
    ) -> Self {
        self.display_mode = Some(display_mode.into());
        self
    }
    /** 设置控件内部的布局密度。 */
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }
    /** 自定义头部布局。 */
    pub fn header_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.header = Some(Rc::new(compose));
        self
    }
    /** 自定义底部布局。 */
    pub fn footer_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.footer = Some(Rc::new(compose));
        self
    }
    /** 判断侧栏是否收起为图标模式。 */
    fn icon_mode(&self) -> bool {
        self.display_mode.as_ref().map_or_else(
            || self.compact.get(),
            |v| {
                matches!(
                    v.get(),
                    MinecraftSidebarDisplayMode::IconOnly
                        | MinecraftSidebarDisplayMode::IconWithLabel
                )
            },
        )
    }
    /** 判断图标下方是否还应保留短标签。 */
    fn show_label(&self) -> bool {
        self.display_mode.as_ref().map_or_else(
            || self.compact_labels.get(),
            |v| v.get() == MinecraftSidebarDisplayMode::IconWithLabel,
        )
    }
    /** 声明位于各分组之前的导航项。 */
    pub fn items(mut self, items: Vec<MinecraftListItem>) -> Self {
        self.items = items;
        self
    }

    /** 分组键、条目选择值均需在侧栏内唯一。 */
    pub fn groups(mut self, groups: Vec<MinecraftSidebarGroup>) -> Self {
        self.groups = groups;
        self
    }

    /** 紧凑模式使用固定方形条目，并通过提示浮层显示名称。 */
    pub fn compact(mut self, compact: impl Into<Binding<bool>>) -> Self {
        self.compact = compact.into();
        self
    }

    /** 收起时在图标下方显示单行名称，完整名称仍用于悬停提示与无障碍朗读。 */
    pub fn compact_labels(mut self, visible: impl Into<Binding<bool>>) -> Self {
        self.compact_labels = visible.into();
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 设置选中项的视觉样式。 */
    pub fn selection_style(mut self, style: MinecraftListSelectionStyle) -> Self {
        self.selection_style = style;
        self
    }

    /** 选择外观预设。 */
    pub fn style(mut self, style: MinecraftListStyle) -> Self {
        self.style = style;
        self
    }

    /** 切换选中项时，在主图标边缘播放白色轨迹。 */
    pub fn icon_selection_trail(mut self, enabled: bool) -> Self {
        self.icon_selection_trail = enabled;
        self
    }

    /** 同时约束展开和折叠状态的导航图标及选中轨迹。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 计算含两侧边线的首选宽度，便于多个导航区共用同一停靠宽度。 */
    pub fn measured_width_at_scale(&self, metrics: &TextMetrics, font_scale: f32) -> f32 {
        let scale = if font_scale.is_finite() && font_scale > 0.0 {
            font_scale
        } else {
            1.0
        };
        if self.icon_mode() {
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

    /** 计算侧栏内容两侧的留白。 */
    fn horizontal_insets(&self) -> f32 {
        2.0 * (BORDER_WIDTH + self.style.row_gap())
    }

    /** 测量收起侧栏所需的最小宽度。 */
    pub(crate) fn compact_width(&self, scale: f32) -> f32 {
        MinecraftListItem::compact_item_height(
            self.icon_size,
            scale,
            self.style == MinecraftListStyle::Raised,
            self.show_label(),
        ) + self.horizontal_insets()
    }

    /** 双向绑定选中值，写入时保留原信号身份。 */
    pub fn bind_selection(mut self, selection: impl Into<Signal<String>>) -> Self {
        self.selection = Some(selection.into());
        self
    }

    /** 限制侧栏高度并启用独立滚动。不设置时按条目自然伸展。 */
    pub fn viewport_height(mut self, height: impl Into<Binding<f32>>) -> Self {
        self.viewport_height = Some(height.into());
        self
    }

    /** 将滚动偏移与外部信号同步。 */
    pub fn bind_scroll_offset(mut self, offset: impl Into<Signal<f32>>) -> Self {
        self.scroll_offset = Some(offset.into());
        self
    }

    /** 重复激活同一页面时仍通知应用，适合收起移动端的临时导航。 */
    pub fn on_activate(mut self, callback: impl FnMut(MinecraftListEvent) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 仅在选择实际改变时通知应用。 */
    pub fn on_change(mut self, callback: impl FnMut(MinecraftListEvent) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 为侧栏分组和条目装配选择与滚动规则。 */
    fn list(
        &self,
        items: &[MinecraftListItem],
        selection: &Signal<String>,
        compact: bool,
        trail: Option<&SharedIconTrail>,
        after_heading: bool,
    ) -> Node {
        let labels = compact && self.show_label();
        let items = items
            .iter()
            .cloned()
            .map(|item| item.with_sidebar_options(trail.cloned(), labels))
            .collect();
        let mut list = MinecraftList::new(items)
            .style(self.style)
            .icon_size(self.icon_size)
            .show_indicator(false)
            .compact(compact)
            .navigation(after_heading)
            .selection_style(self.selection_style)
            .disabled(self.disabled.clone())
            .bind_selection(selection.clone())
            .density(self.density.unwrap_or(Density::Comfortable));
        if let Some(callback) = self.on_activate.clone() {
            list = list.on_activate(move |event| callback.borrow_mut()(event));
        }
        if let Some(callback) = self.on_change.clone() {
            list = list.on_change(move |event| callback.borrow_mut()(event));
        }
        Node::component("items", Layout::default(), list)
    }
}

impl Default for MinecraftSidebar {
    /** 返回侧边栏的默认配置。 */
    fn default() -> Self {
        Self::new()
    }
}

/** 维护侧栏的分组、选择和滚动位置。 */
#[derive(Default)]
struct SidebarState {
    /** 未绑定外部值时的选中项。 */
    local_selection: Option<Signal<String>>,
    /** 图标切换时沿用的轨迹状态。 */
    trail: Option<SharedIconTrail>,
}

impl Component for MinecraftSidebar {
    /** 将侧边栏的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let layout = context.layout();
        let bounded = layout.has_bounded_height();
        let dock = context.inherited::<DockWidth>();
        let docked = dock.is_some();
        let narrow_dock = dock.is_some_and(|dock| {
            let compact_width = self.compact_width(context.font_size(1.0));
            dock.0 <= compact_width
                || context.available_width() <= compact_width - 2.0 * BORDER_WIDTH
        });
        let automatic = self
            .display_mode
            .as_ref()
            .is_some_and(|v| v.get() == MinecraftSidebarDisplayMode::Auto)
            && context.available_width() < context.font_size(160.);
        let compact = narrow_dock || automatic || self.icon_mode();
        let font_size = context.font_size(14.0);
        /* 只有显式请求自动宽度才遍历导航文本，固定宽度和填充布局无需字形测量。 */
        let intrinsic_width = (!docked && layout.width_rule == Some(Length::Auto)).then(|| {
            let metrics = context.inherited::<TextMetrics>().unwrap_or_default();
            /* 自动宽度由布局器另加实际保留的边框和用户内边距。 */
            (if compact {
                self.compact_width(context.font_size(1.))
            } else {
                self.measured_width_at_scale(&metrics, context.font_size(1.))
            }) - 2. * BORDER_WIDTH
        });
        let theme = context.inherited::<MinecraftTheme>();
        let colors = theme.as_deref().unwrap_or(&ORE_COLORS);
        let state = context.state(SidebarState::default);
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
            /* 让展开、收起及不同组共用一次选中变化。 */
            trail.borrow_mut().select(active.then_some(key.as_str()));
            Some(trail.clone())
        } else {
            state.trail = None;
            None
        };

        let raised = self.style == MinecraftListStyle::Raised;
        let inset = self.style.row_gap();
        /* 立体模式收起标题后用两倍行距分组，首组上方只保留正常边距。 */
        let section_gap = if compact { 2.0 * inset } else { 0.0 };
        let height = self.viewport_height.as_ref().map(Binding::get);
        let scrolling = height.is_some() || bounded || layout.max_height.is_some();
        let fixed = self.header.is_some() || self.footer.is_some();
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

        /* 滚动导航和固定设置入口共用四边留白，紧凑时图标行仍为正方形。 */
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
            /* 有限高度时填满剩余区域，仅指定上限时允许短列表收缩。 */
            let rule = if bounded || (fixed && height.is_some()) {
                Length::Fill
            } else {
                Length::Auto
            };
            Node::component_with_children(
                "pane",
                Layout {
                    height: if fixed { None } else { height },
                    height_rule: (height.is_none() || fixed).then_some(rule),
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
        /* 停靠区域统一持有边线，独立侧栏将框线交给当前节点参与合并。 */
        let surface = SidebarSurface {
            fill: colors.surface,
            edges: (!docked).then_some(SideEdges(colors.border)),
            intrinsic_width,
        };
        let children = if fixed {
            let mut children = Vec::new();
            if let Some(slot) = &self.header {
                children.push(Node::column("header", Layout::default(), 0., slot()));
            }
            children.push(pane);
            if let Some(slot) = &self.footer {
                children.push(Node::column("footer", Layout::default(), 0., slot()));
            }
            vec![Node::column(
                "sidebar",
                Layout {
                    height,
                    ..Layout::default()
                },
                0.,
                children,
            )]
        } else {
            vec![pane]
        };
        let element = Element::new(surface).with_children(0.0, children);
        if let Some(trail) = trail {
            element.with_animation(move |now| trail.borrow_mut().advance(now))
        } else {
            element
        }
    }
}

/** 绘制侧边栏的底色与分隔边缘。 */
struct SidebarSurface {
    /** 当前状态使用的填充色。 */
    fill: u32,
    /** 参与绘制的边框方向。 */
    edges: Option<SideEdges>,
    /** 无外部宽度约束时所需的自然宽度。 */
    intrinsic_width: Option<f32>,
}

impl ElementExt for SidebarSurface {
    /** 返回未施加外部约束时的逻辑高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        self.intrinsic_width
    }

    /** 提供参与相邻边框合并的边缘信息。 */
    fn border_frame(&self) -> Option<BorderFrame> {
        self.edges?.border_frame()
    }

    /** 根据布局结果和交互状态记录绘制命令。 */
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

/** 侧栏分组标题。 */
#[derive(Clone)]
struct GroupHeading {
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 当前显示的文字。 */
    text: u32,
    /** 分隔线的绘制配置。 */
    divider: Option<[u32; 2]>,
}

impl Component for GroupHeading {
    /** 将本次声明与挂载状态组合成可布局的元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for GroupHeading {
    /** 返回未施加外部约束时的逻辑高度。 */
    fn height(&self) -> f32 {
        if self.title.is_some() {
            GROUP_HEIGHT.max(self.font_size * 1.4 + 12.0)
        } else {
            12.0
        }
    }

    /** 根据布局结果和交互状态记录绘制命令。 */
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
