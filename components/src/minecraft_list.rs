//! 共享选择与事件，行表面、选中反馈和行间分隔独立配置。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, InputSource, Insets, Layout, Node, Rect, Signal,
};

use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{MinecraftListItem, MinecraftTooltip, MinecraftTooltipPlacement};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListStyle {
    #[default]
    Flat,
    Raised,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListDivider {
    #[default]
    None,
    Full,
    Inset,
}

/// 不保留选择、单选或多选。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListMode {
    #[default]
    None,
    Single,
    Multiple,
}

/// 列表中选中项的绘制方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListSelectionStyle {
    #[default]
    Outline,
    LeadingAccent,
    Fill,
}

/// 用户激活列表项后提交的值、选择结果及输入来源。
pub struct MinecraftListEvent {
    pub value: String,
    pub selection: Vec<String>,
    pub source: InputSource,
}

type ChangeHandler = Rc<RefCell<dyn FnMut(MinecraftListEvent)>>;

/// 带独立列表项和可选响应式选择绑定的列表。
pub struct MinecraftList {
    items: Vec<MinecraftListItem>,
    mode: MinecraftListMode,
    show_radio: bool,
    compact: bool,
    icon_size: f32,
    style: MinecraftListStyle,
    divider: MinecraftListDivider,
    gutter: f32,
    after_heading: bool,
    selection_style: MinecraftListSelectionStyle,
    disabled: Binding<bool>,
    single: Option<Signal<String>>,
    multiple: Option<Signal<Vec<String>>>,
    on_change: Option<ChangeHandler>,
}

impl MinecraftList {
    /// 图标列表分配此宽度时，默认条目正好为正方形。
    pub const COMPACT_WIDTH: f32 = MinecraftListItem::COMPACT_SIDE;

    pub fn new(items: Vec<MinecraftListItem>) -> Self {
        Self {
            items,
            mode: MinecraftListMode::None,
            show_radio: true,
            compact: false,
            icon_size: DEFAULT_ICON_SIZE,
            style: MinecraftListStyle::Flat,
            divider: MinecraftListDivider::None,
            gutter: 0.0,
            after_heading: false,
            selection_style: MinecraftListSelectionStyle::Outline,
            disabled: false.into(),
            single: None,
            multiple: None,
            on_change: None,
        }
    }

    pub fn items(mut self, items: Vec<MinecraftListItem>) -> Self {
        self.items = items;
        self
    }

    pub fn style(mut self, style: MinecraftListStyle) -> Self {
        self.style = style;
        self
    }

    pub fn divider(mut self, divider: MinecraftListDivider) -> Self {
        self.divider = divider;
        self
    }

    /// 侧栏背景铺满整行，只有图文内容需要给滚动槽留出位置。
    pub(crate) fn navigation(mut self, gutter: f32, after_heading: bool) -> Self {
        self.gutter = gutter;
        self.after_heading = after_heading;
        self
    }

    pub fn mode(mut self, mode: MinecraftListMode) -> Self {
        self.mode = mode;
        self
    }

    /// 单选模式下控制左侧指示器是否显示。
    pub fn show_radio(mut self, show_radio: bool) -> Self {
        self.show_radio = show_radio;
        self
    }

    /// 只显示有主图标的列表项图标，并在悬停或键盘聚焦时显示名称。
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// 列表项左右图标的默认边长，条目可单独覆盖。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /// 设置选中项的视觉反馈方式。
    pub fn selection_style(mut self, style: MinecraftListSelectionStyle) -> Self {
        self.selection_style = style;
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn bind_single(mut self, value: Signal<String>) -> Self {
        self.mode = MinecraftListMode::Single;
        self.single = Some(value);
        self
    }

    pub fn bind_multiple(mut self, values: Signal<Vec<String>>) -> Self {
        self.mode = MinecraftListMode::Multiple;
        self.multiple = Some(values);
        self
    }

    /// 在激活成功并提交选择后调用，普通模式同样发送激活事件。
    pub fn on_change(mut self, callback: impl FnMut(MinecraftListEvent) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftList {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let local = cx.state(|| LocalSelection {
            single: Signal::new(None),
            multiple: Signal::new(Vec::new()),
        });
        let selection = match self.mode {
            MinecraftListMode::None => Selection::None,
            MinecraftListMode::Single => self.single.clone().map_or_else(
                || Selection::LocalSingle(local.single.clone()),
                Selection::Single,
            ),
            MinecraftListMode::Multiple => Selection::Multiple(
                self.multiple
                    .clone()
                    .unwrap_or_else(|| local.multiple.clone()),
            ),
        };
        let group = Rc::new(ListGroup {
            mode: self.mode,
            icon_size: self.icon_size,
            style: self.style,
            show_radio: self.show_radio,
            selection_style: self.selection_style,
            disabled: self.disabled.clone(),
            selection,
            on_change: self.on_change.clone(),
        });
        let mut after_divider = self.after_heading;
        let items = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let mut item = item.clone();
                item.after_divider = after_divider;
                // 立体行已有完整边框，只有相邻的平面行需要额外分隔。
                if self.divider != MinecraftListDivider::None
                    && item.surface_style(self.style) == MinecraftListStyle::Flat
                    && let Some(next) = self.items.get(index + 1)
                    && next.surface_style(self.style) == MinecraftListStyle::Flat
                {
                    item.set_divider(self.divider, next, &group);
                }
                after_divider = item.divider != MinecraftListDivider::None;
                list_row(item, self.compact, self.gutter, &group)
            })
            .collect();
        let gap = if self.style == MinecraftListStyle::Raised {
            4.0
        } else {
            0.0
        };
        let items = Node::column("items", Layout::default(), gap, items);
        let theme = cx.inherited::<MinecraftTheme>();
        let surface = theme.as_deref().unwrap_or(&ORE_COLORS).surface;
        Element::new(Rect::new(0.0).with_fill(surface)).with_children(0.0, vec![items])
    }
}

fn list_row(
    mut item: MinecraftListItem,
    compact: bool,
    gutter: f32,
    group: &Rc<ListGroup>,
) -> Node {
    let id = item.value().to_owned();
    let mut layout = Layout::default();
    if gutter > 0.0 {
        let inset = Insets::new(0.0, 0.0, gutter, 0.0);
        if item.surface_style(group.style) == MinecraftListStyle::Raised {
            layout.margin = inset;
        } else {
            layout.padding = Some(inset);
        }
    }
    item = item.with_group(group.clone());
    if compact {
        item = item.compact(true);
    }
    if let Some(label) = item.compact_label() {
        // 使用浮层显示名称，提示不占据窄边栏的布局宽度。
        let tooltip = MinecraftTooltip::new(label)
            .placement(MinecraftTooltipPlacement::End)
            .delay(180)
            .trigger(move || Node::component("item", layout, item.clone()));
        return Node::component(id, Layout::default(), tooltip);
    }
    Node::component(id, layout, item)
}

struct LocalSelection {
    single: Signal<Option<String>>,
    multiple: Signal<Vec<String>>,
}

enum Selection {
    None,
    LocalSingle(Signal<Option<String>>),
    Single(Signal<String>),
    Multiple(Signal<Vec<String>>),
}

pub(crate) struct ListGroup {
    pub(crate) mode: MinecraftListMode,
    pub(crate) icon_size: f32,
    pub(crate) style: MinecraftListStyle,
    pub(crate) show_radio: bool,
    pub(crate) selection_style: MinecraftListSelectionStyle,
    pub(crate) disabled: Binding<bool>,
    selection: Selection,
    on_change: Option<ChangeHandler>,
}

impl ListGroup {
    pub(crate) fn selected(&self, value: &str) -> bool {
        match &self.selection {
            Selection::None => false,
            Selection::LocalSingle(signal) => signal.get().as_deref() == Some(value),
            Selection::Single(signal) => signal.get() == value,
            Selection::Multiple(signal) => signal.get().iter().any(|item| item == value),
        }
    }

    pub(crate) fn activate(&self, value: &str, source: InputSource) {
        let selection = match &self.selection {
            Selection::None => Vec::new(),
            Selection::LocalSingle(signal) => {
                signal.set(Some(value.to_owned()));
                vec![value.to_owned()]
            }
            Selection::Single(signal) => {
                signal.set(value.to_owned());
                vec![value.to_owned()]
            }
            Selection::Multiple(signal) => {
                let mut selected = signal.get();
                let previous_len = selected.len();
                selected.retain(|item| item != value);
                if previous_len == selected.len() {
                    selected.push(value.to_owned());
                }
                signal.set(selected.clone());
                selected
            }
        };
        if let Some(callback) = &self.on_change {
            (callback.borrow_mut())(MinecraftListEvent {
                value: value.to_owned(),
                selection,
                source,
            });
        }
    }
}
