//! 可展开和折叠的导航侧栏，复用列表的输入、选择和绘制能力。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Label,
    Layout, Length, Node, Rect, Signal, VisualState,
};

use crate::minecraft_layout::SideEdges;
use crate::minecraft_list_item::SharedIconTrail;
use crate::minecraft_scroll_view::ScrollOverlay;
use crate::ore_ui::rect;
use crate::oreui_size::{
    BORDER_WIDTH, DEFAULT_ICON_SIZE, GROUP_HEIGHT, LIST_INSET, valid_icon_size,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{
    MinecraftList, MinecraftListEvent, MinecraftListItem, MinecraftListSelectionStyle,
    MinecraftListStyle, MinecraftScrollView,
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
    /// 紧凑侧栏只占方形图标行和两条边，滚动指示条覆盖在行内。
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
        gutter: f32,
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
            .navigation(gutter, after_heading)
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
    overlay: ScrollOverlay,
}

impl Component for MinecraftSidebar {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let bounded = cx.layout().has_bounded_height();
        let docked = cx.inherited::<SideEdges>().is_some();
        let narrow_dock =
            docked && cx.available_width() <= Self::COMPACT_WIDTH - 2.0 * BORDER_WIDTH;
        let font_size = cx.font_size(14.0);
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
        let height = self.viewport_height.as_ref().map(Binding::get);
        let scrolling = height.is_some() || bounded;
        // 仅展开时为文字预留滚动槽，收起后图标按整行居中。
        let gutter = if scrolling && !compact {
            MinecraftScrollView::SCROLLBAR_GUTTER
        } else {
            0.0
        };
        let mut sections = Vec::with_capacity(1 + self.groups.len());
        if !self.items.is_empty() {
            sections.push(self.list(
                &self.items,
                &selection,
                compact,
                trail.as_ref(),
                gutter,
                false,
            ));
        }
        for group in &self.groups {
            // 折叠后只保留组间留白和分隔线。
            let heading = Node::component(
                "heading",
                Layout::default(),
                GroupHeading {
                    title: (!compact).then(|| group.title.clone()),
                    font_size,
                    gutter,
                    text: colors.text_secondary,
                    dark: colors.group_dark,
                    light: colors.group_light,
                },
            );
            sections.push(Node::column(
                format!("group:{}", group.id),
                Layout::default(),
                0.0,
                vec![
                    heading,
                    self.list(
                        &group.items,
                        &selection,
                        compact,
                        trail.as_ref(),
                        gutter,
                        true,
                    ),
                ],
            ));
        }

        let pane = if scrolling {
            let mut scroll = MinecraftScrollView::new(Vec::new())
                .with_children()
                .frame(false);
            if let Some(offset) = &self.scroll_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            scroll.overlay_node(
                &mut state.overlay,
                Layout {
                    height,
                    height_rule: height.is_none().then_some(Length::Fill),
                    ..Layout::default()
                },
                sections,
                compact,
            )
        } else {
            Node::column("pane", Layout::default(), 0.0, sections)
        };
        // 停靠时父布局已经分配和绘制两条边。独立侧栏在同一宽度内自行留边。
        let surface = Rect::new(0.0).with_fill(colors.surface);
        let (surface, pane) = if docked {
            (surface, pane)
        } else {
            let surface = surface.with_foreground(SideEdges(colors.border), Insets::default());
            let inset = Layout {
                padding: Some(Insets::new(BORDER_WIDTH, 0.0, BORDER_WIDTH, 0.0)),
                ..Layout::default()
            };
            (surface, Node::column("interior", inset, 0.0, vec![pane]))
        };
        let element = Element::new(surface).with_children(0.0, vec![pane]);
        if let Some(trail) = trail {
            element.with_animation(move |now| trail.borrow_mut().advance(now))
        } else {
            element
        }
    }
}

#[derive(Clone)]
struct GroupHeading {
    title: Option<Binding<String>>,
    font_size: f32,
    gutter: f32,
    text: u32,
    dark: u32,
    light: u32,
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
            let area =
                Insets::new(LIST_INSET, 4.0, self.gutter + 4.0, 2.0 * BORDER_WIDTH).apply(bounds);
            Label::paint_text(out, &title.get(), area, self.font_size, self.text, false);
        }
        let edge = BORDER_WIDTH.min(bounds.height * 0.5);
        let y = bounds.y + bounds.height - 2.0 * edge;
        rect(out, bounds.x, y, bounds.width, edge, self.dark);
        rect(out, bounds.x, y + edge, bounds.width, edge, self.light);
    }
}
