//! 可展开和折叠的导航侧栏，复用列表的输入、选择和绘制能力。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect, Signal,
};

use crate::minecraft_list_item::SharedIconTrail;
use crate::{
    MinecraftDivider, MinecraftList, MinecraftListEvent, MinecraftListItem,
    MinecraftListSelectionStyle, MinecraftScrollView, MinecraftText,
};

const PADDING: f32 = 3.0;
const GAP: f32 = 3.0;
const HEADING_HEIGHT: f32 = 24.0;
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
    disabled: Binding<bool>,
    selection_style: MinecraftListSelectionStyle,
    icon_selection_trail: bool,
    selection: Option<Signal<String>>,
    viewport_height: Option<Binding<f32>>,
    scroll_offset: Option<Signal<f32>>,
    on_change: Option<ChangeHandler>,
}

impl MinecraftSidebar {
    /// 包含内边距和滚动条预留空间的图标栏宽度。
    pub const COMPACT_WIDTH: f32 =
        MinecraftList::COMPACT_WIDTH + MinecraftScrollView::SCROLLBAR_GUTTER + 2.0 * PADDING;

    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            groups: Vec::new(),
            compact: false.into(),
            disabled: false.into(),
            selection_style: MinecraftListSelectionStyle::Outline,
            icon_selection_trail: false,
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

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn selection_style(mut self, style: MinecraftListSelectionStyle) -> Self {
        self.selection_style = style;
        self
    }

    /// 切换选中项时，在主图标边缘播放白色轨迹。
    pub fn icon_selection_trail(mut self, enabled: bool) -> Self {
        self.icon_selection_trail = enabled;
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
        id: &str,
        items: &[MinecraftListItem],
        selection: &Signal<String>,
        compact: bool,
        trail: Option<&SharedIconTrail>,
    ) -> Node {
        let items = items
            .iter()
            .cloned()
            .map(|item| item.with_icon_trail(trail.cloned()))
            .collect();
        let mut list = MinecraftList::new(items)
            .show_radio(false)
            .compact(compact)
            .selection_style(self.selection_style)
            .disabled(self.disabled.clone())
            .bind_single(selection.clone());
        if let Some(callback) = self.on_change.clone() {
            list = list.on_change(move |event| callback.borrow_mut()(event));
        }
        Node::component(
            id,
            Layout {
                width: compact.then_some(MinecraftList::COMPACT_WIDTH),
                ..Layout::default()
            },
            list,
        )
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
        let compact = self.compact.get();
        let mut sections = Vec::with_capacity(1 + self.groups.len());
        if !self.items.is_empty() {
            sections.push(self.list("items", &self.items, &selection, compact, trail.as_ref()));
        }
        for group in &self.groups {
            let layout = Layout {
                height: Some(HEADING_HEIGHT),
                width: compact.then_some(MinecraftList::COMPACT_WIDTH),
                ..Layout::default()
            };
            // 标题和分隔线等高，折叠时不改变相邻条目的滚动位置。
            let heading = if compact {
                MinecraftDivider::new().into_node("heading", layout)
            } else {
                Node::component(
                    "heading",
                    Layout {
                        padding: Some(Insets::new(8.0, 0.0, 0.0, 0.0)),
                        ..layout
                    },
                    MinecraftText::new(group.title.clone())
                        .font_size(13.0)
                        .color(0xffd0d1d4),
                )
            };
            sections.push(Node::column(
                format!("group:{}", group.id),
                Layout::default(),
                GAP,
                vec![
                    heading,
                    self.list("items", &group.items, &selection, compact, trail.as_ref()),
                ],
            ));
        }

        let padding = Some(PADDING.into());
        let height = self.viewport_height.as_ref().map(Binding::get);
        let pane = if let Some(height) = height {
            let mut scroll = MinecraftScrollView::new(Vec::new())
                .with_children()
                .frame(false);
            if let Some(offset) = &self.scroll_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            Node::component_with_children(
                "pane",
                Layout {
                    padding,
                    height: Some(height),
                    ..Layout::default()
                },
                scroll,
                GAP,
                sections,
            )
        } else {
            Node::column(
                "pane",
                Layout {
                    padding,
                    ..Layout::default()
                },
                GAP,
                sections,
            )
        };
        let element = Element::new(Rect::new(0.0)).with_children(0.0, vec![pane]);
        if let Some(trail) = trail {
            element.with_animation(move |now| trail.borrow_mut().advance(now))
        } else {
            element
        }
    }
}
