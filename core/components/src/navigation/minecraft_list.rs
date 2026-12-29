/*! 共享选择与事件，行表面、选中反馈和行间分隔独立配置。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, InputSource, Insets, Layout, Node, Rect,
    ScrollController, Signal,
};

use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{
    Density, MinecraftListItem, MinecraftTooltip, MinecraftTooltipPlacement,
    MinecraftVirtualScroll, design::frame::NestedContent,
};

/** 列表容器的表面样式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListStyle {
    /** 平面外观。 */
    #[default]
    Flat,
    /** 使用立体高光与阴影。 */
    Raised,
}

impl MinecraftListStyle {
    /** 立体行之间的间距也用于侧栏边缘，让外框四周的留白一致。 */
    pub(crate) fn row_gap(self) -> f32 {
        match self {
            Self::Flat => 0.0,
            Self::Raised => 6.0,
        }
    }
}

/** 相邻列表项间分隔线的绘制范围。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListDivider {
    /** 不绘制分隔线。 */
    #[default]
    None,
    /** 横跨整行绘制分隔线。 */
    Full,
    /** 在左右留白之间绘制分隔线。 */
    Inset,
}

/** 不保留选择、单选或多选。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListMode {
    /** 只响应激活，不管理选中项。 */
    #[default]
    None,
    /** 单选，允许取消。 */
    Single,
    /** 允许多选。 */
    Multiple,
}

/** 列表中选中项的绘制方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftListSelectionStyle {
    /** 根据当前配置自动选择。 */
    #[default]
    Auto,
    /** 仅通过指示器表达选中状态。 */
    IndicatorOnly,
    /** 使用外框标记选中项。 */
    Outline,
    /** 在起始端显示强调色条。 */
    LeadingAccent,
    /** 使用填充色标记选中项。 */
    Fill,
}

/** 单选或复选标记的位置。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum MinecraftIndicatorPosition {
    /** 放在文字起始侧。 */
    #[default]
    Leading,
    /** 放在文字末尾。 */
    Trailing,
}

/** 可空单选、多选和保留非空选择的旧式绑定通过同一入口接入。 */
#[derive(Clone)]
pub enum MinecraftListSelectionBinding {
    /** 单选，允许取消。 */
    Single(/** 可以为空的单选业务键。 */ Signal<Option<String>>),
    /** 必须保留一个选中的业务键。 */
    Required(/** 必须保留一个选中项的业务键。 */ Signal<String>),
    /** 允许多选。 */
    Multiple(/** 按选择顺序记录的业务键列表。 */ Signal<Vec<String>>),
}
impl<T> From<&Signal<T>> for MinecraftListSelectionBinding
where
    Self: From<Signal<T>>,
{
    /** 从借用信号建立双向绑定，不复制当前值。 */
    fn from(source: &Signal<T>) -> Self {
        Self::from(Signal::from(source))
    }
}

impl From<Signal<Option<String>>> for MinecraftListSelectionBinding {
    /** 将输入转换为 MinecraftListSelectionBinding，保留原值的类型语义。 */
    fn from(s: Signal<Option<String>>) -> Self {
        Self::Single(s)
    }
}
impl From<Signal<String>> for MinecraftListSelectionBinding {
    /** 将输入转换为 MinecraftListSelectionBinding，保留原值的类型语义。 */
    fn from(s: Signal<String>) -> Self {
        Self::Required(s)
    }
}
impl From<Signal<Vec<String>>> for MinecraftListSelectionBinding {
    /** 将输入转换为 MinecraftListSelectionBinding，保留原值的类型语义。 */
    fn from(s: Signal<Vec<String>>) -> Self {
        Self::Multiple(s)
    }
}

/** 用户激活列表项后提交的值、选择结果及输入来源。 */
pub struct MinecraftListEvent {
    /** 独立于显示文案的业务值。 */
    pub value: String,
    /** 本次操作后的选中项集合。 */
    pub selection: Vec<String>,
    /** 触发此次操作的输入来源。 */
    pub source: InputSource,
}

/** 带独立列表项和可选响应式选择绑定的列表。 */
pub struct MinecraftList {
    /** 按声明顺序排列的项目。 */
    items: Rc<[MinecraftListItem]>,
    /** 用于定位条目和读取滚动状态的控制器。 */
    controller: Option<ScrollController>,
    /** 当前使用的行为模式。 */
    mode: MinecraftListMode,
    /** 是否显示选择指示器。 */
    show_indicator: bool,
    /** 是否采用紧凑布局。 */
    compact: bool,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 当前使用的样式。 */
    style: MinecraftListStyle,
    /** 分隔线的绘制配置。 */
    divider: MinecraftListDivider,
    /** 是否紧随分组标题。 */
    after_heading: bool,
    /** 选中项的标记方式。 */
    selection_style: MinecraftListSelectionStyle,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 由外部传入的选择值来源。 */
    binding: Option<MinecraftListSelectionBinding>,
    /** 由外部提供的受控值。 */
    controlled: Option<Binding<Option<String>>>,
    /** 首次挂载时使用的初始值。 */
    initial: Option<String>,
    /** 影响高度和留白的密度配置。 */
    density: Option<Density>,
    /** 列表项的逻辑高度。 */
    item_height: Option<f32>,
    /** 单项内容的内边距。 */
    item_padding: Option<Insets>,
    /** 相邻条目的逻辑间距。 */
    item_gap: Option<f32>,
    /** 选择标记所在的一侧。 */
    indicator_position: MinecraftIndicatorPosition,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::EventHandler<MinecraftListEvent>>,
    /** 选择发生变化时发送条目值、当前选择和输入来源。 */
    on_change: Option<crate::EventHandler<MinecraftListEvent>>,
}

impl MinecraftList {
    /** 图标列表分配此宽度时，默认条目正好为正方形。 */
    pub const COMPACT_WIDTH: f32 = MinecraftListItem::COMPACT_SIDE;

    /** 按条目顺序创建列表。 */
    pub fn new(items: Vec<MinecraftListItem>) -> Self {
        Self {
            items: items.into(),
            controller: None,
            mode: MinecraftListMode::None,
            show_indicator: true,
            compact: false,
            icon_size: DEFAULT_ICON_SIZE,
            style: MinecraftListStyle::Flat,
            divider: MinecraftListDivider::None,
            after_heading: false,
            selection_style: MinecraftListSelectionStyle::Auto,
            disabled: false.into(),
            binding: None,
            controlled: None,
            initial: None,
            density: None,
            item_height: None,
            item_padding: None,
            item_gap: None,
            indicator_position: MinecraftIndicatorPosition::Leading,
            on_activate: None,
            on_change: None,
        }
    }

    /** 提供按显示顺序排列的条目。 */
    pub fn items(mut self, items: Vec<MinecraftListItem>) -> Self {
        self.items = items.into();
        self
    }

    /** 在指定高度的列表内按需挂载。业务值用作稳定键，展开和副标题按实际高度测量。 */
    pub fn virtualized(mut self, controller: &ScrollController) -> Self {
        self.controller = Some(controller.clone());
        self
    }

    /** 选择外观预设。 */
    pub fn style(mut self, style: MinecraftListStyle) -> Self {
        self.style = style;
        self
    }

    /** 配置内容之间的分隔线。 */
    pub fn divider(mut self, divider: MinecraftListDivider) -> Self {
        self.divider = divider;
        self
    }

    /** 首行紧邻侧栏标题时，复用标题下方的分隔线。 */
    pub(crate) fn navigation(mut self, after_heading: bool) -> Self {
        self.after_heading = after_heading;
        self
    }

    /** 指定列表的选择模式。 */
    pub fn mode(mut self, mode: MinecraftListMode) -> Self {
        if mode != self.mode {
            self.binding = None;
            self.controlled = None;
        }
        self.mode = mode;
        self
    }

    /** 单选模式下控制左侧指示器是否显示。 */
    pub fn show_indicator(mut self, show: bool) -> Self {
        self.show_indicator = show;
        self
    }

    /** 只显示有主图标的列表项图标，并在悬停或键盘聚焦时显示名称。 */
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /** 列表项左右图标的默认边长，条目可单独覆盖。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 设置选中项的视觉反馈方式。 */
    pub fn selection_style(mut self, style: MinecraftListSelectionStyle) -> Self {
        self.selection_style = style;
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 设置控件内部的布局密度。 */
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }
    /** 设置列表项的逻辑高度。 */
    pub fn item_height(mut self, item_height: f32) -> Self {
        self.item_height =
            Some(item_height).filter(|item_height| item_height.is_finite() && *item_height > 0.);
        self
    }
    /** 配置单个条目的内边距。 */
    pub fn item_padding(mut self, item_padding: impl Into<Insets>) -> Self {
        self.item_padding = Some(item_padding.into());
        self
    }
    /** 设置相邻条目之间的间距。 */
    pub fn item_gap(mut self, item_gap: f32) -> Self {
        self.item_gap = Some(item_gap).filter(|item_gap| item_gap.is_finite() && *item_gap >= 0.);
        self
    }
    /** 选择单选或多选标记的位置。 */
    pub fn indicator_position(mut self, indicator_position: MinecraftIndicatorPosition) -> Self {
        self.indicator_position = indicator_position;
        self
    }
    /** 双向绑定选中值，写入时保留原信号身份。 */
    pub fn bind_selection(mut self, value: impl Into<MinecraftListSelectionBinding>) -> Self {
        let binding = value.into();
        self.mode = if matches!(binding, MinecraftListSelectionBinding::Multiple(_)) {
            MinecraftListMode::Multiple
        } else {
            MinecraftListMode::Single
        };
        self.binding = Some(binding);
        self.controlled = None;
        self.initial = None;
        self
    }
    /** 指定非受控实例首次挂载时的选中值。 */
    pub fn default_selection(mut self, default_selection: Option<String>) -> Self {
        self.mode = MinecraftListMode::Single;
        self.initial = default_selection;
        self.binding = None;
        self.controlled = None;
        self
    }
    /** 从外部读取当前选择，用户操作不会改写传入值。 */
    pub fn selection(mut self, selection: impl Into<Binding<Option<String>>>) -> Self {
        self.mode = MinecraftListMode::Single;
        self.binding = None;
        self.controlled = Some(selection.into());
        self.initial = None;
        self
    }
    /** 接收激活项的业务值和输入来源。 */
    pub fn on_activate(mut self, callback: impl FnMut(MinecraftListEvent) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }
    /** 普通列表和重复选择不会产生值变化。每次激活请使用 on_activate。 */
    pub fn on_change(mut self, callback: impl FnMut(MinecraftListEvent) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftList {
    /** 判断内容是否延伸到父容器边缘。 */
    fn edge_to_edge(&self) -> bool {
        true
    }
    /** 将列表的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let nested = context.inherited::<NestedContent>().is_some();
        let density = Density::resolve(context, self.density, Density::Compact);
        let local = context.state(|| LocalSelection {
            single: Signal::new(self.initial.clone()),
            multiple: Signal::new(Vec::new()),
        });
        let selection = match (&self.binding, &self.controlled) {
            (Some(MinecraftListSelectionBinding::Single(s)), _) => {
                Selection::LocalSingle(s.clone())
            }
            (Some(MinecraftListSelectionBinding::Required(s)), _) => Selection::Single(s.clone()),
            (Some(MinecraftListSelectionBinding::Multiple(s)), _) => Selection::Multiple(s.clone()),
            (_, Some(v)) => Selection::Controlled(v.clone()),
            _ => match self.mode {
                MinecraftListMode::None => Selection::None,
                MinecraftListMode::Single => Selection::LocalSingle(local.single.clone()),
                MinecraftListMode::Multiple => Selection::Multiple(local.multiple.clone()),
            },
        };
        let has_indicator =
            self.show_indicator && self.mode != MinecraftListMode::None && !self.compact;
        let selection_style = match self.selection_style {
            MinecraftListSelectionStyle::Auto
                if nested && has_indicator && self.mode == MinecraftListMode::Single =>
            {
                MinecraftListSelectionStyle::IndicatorOnly
            }
            MinecraftListSelectionStyle::Auto => MinecraftListSelectionStyle::Outline,
            MinecraftListSelectionStyle::IndicatorOnly if !has_indicator => {
                MinecraftListSelectionStyle::Outline
            }
            style => style,
        };
        let group = Rc::new(ListGroup {
            mode: self.mode,
            icon_size: self.icon_size,
            style: self.style,
            divider: self.divider,
            show_indicator: self.show_indicator,
            selection_style,
            density,
            item_height: self.item_height,
            item_padding: self.item_padding,
            indicator_position: self.indicator_position,
            on_activate: self.on_activate.clone(),
            disabled: self.disabled.clone(),
            selection,
            on_change: self.on_change.clone(),
        });
        let rows = ListRows {
            items: self.items.clone(),
            group,
            compact: self.compact,
            after_heading: self.after_heading,
        };
        let gap = self.item_gap.unwrap_or_else(|| self.style.row_gap());
        let items = if let Some(controller) = &self.controller {
            let keys = self.items.clone();
            let list = MinecraftVirtualScroll::new(keys.len(), 40., move |index| {
                let mut layout = Layout::default();
                if index + 1 < rows.items.len() {
                    layout.margin.bottom = gap;
                }
                rows.row(index, layout)
            })
            .item_key(move |index| keys[index].value().to_owned())
            .estimated_item_size(self.item_height.unwrap_or(MinecraftListItem::COMPACT_SIDE) + gap)
            .disabled(self.disabled.clone())
            .controller(controller);
            let layout = Layout {
                height: context.layout().height,
                padding: Some(Insets::default()),
                ..Layout::default()
            };
            Node::component("items", layout, list)
        } else {
            let children = (0..self.items.len())
                .map(|i| rows.row(i, Layout::default()))
                .collect();
            Node::column("items", Layout::default(), gap, children)
        }
        .with_context(Rc::new(NestedContent));
        let theme = context.inherited::<MinecraftTheme>();
        let surface = theme.as_deref().unwrap_or(&ORE_COLORS).surface;
        Element::new(if nested {
            Rect::new(0.)
        } else {
            Rect::new(0.0).with_fill(surface)
        })
        .with_children(0.0, vec![items])
    }
}

/** 相邻项决定分隔线，即使前一行刚好在可见范围外也保留相同外观。 */
struct ListRows {
    /** 按声明顺序排列的项目。 */
    items: Rc<[MinecraftListItem]>,
    /** 当前条目所属的组及其选择规则。 */
    group: Rc<ListGroup>,
    /** 是否采用紧凑布局。 */
    compact: bool,
    /** 是否紧随分组标题。 */
    after_heading: bool,
}
impl ListRows {
    /** 按列表样式决定相邻条目之间的分隔方式。 */
    fn divider(&self, index: usize) -> MinecraftListDivider {
        let item = &self.items[index];
        let flat = |item: &MinecraftListItem| {
            item.surface_style(self.group.style) == MinecraftListStyle::Flat
        };
        if self.group.divider != MinecraftListDivider::None
            && flat(item)
            && self.items.get(index + 1).is_some_and(flat)
        {
            self.group.divider
        } else {
            item.divider
        }
    }
    /** 根据当前业务项构建可选择的列表行。 */
    fn row(&self, index: usize, layout: Layout) -> Node {
        let mut item = self.items[index].clone();
        item.after_divider = if index == 0 {
            self.after_heading
        } else {
            self.divider(index - 1) != MinecraftListDivider::None
        };
        item.divider = self.divider(index);
        let compact = self.compact;
        let group = &self.group;
        let id = item.value().to_owned();
        item = item.with_group(group.clone());
        if compact {
            item = item.compact(true);
        }
        if let Some(label) = item.compact_label() {
            /* 使用浮层显示名称，提示不占据窄边栏的布局宽度。 */
            let tooltip = MinecraftTooltip::new(label)
                .placement(MinecraftTooltipPlacement::End)
                .delay(180)
                .trigger(move || Node::component("item", Layout::default(), item.clone()));
            return Node::component(id, layout, tooltip);
        }
        Node::component(id, layout, item)
    }
}

/** 仅由当前列表持有的选择状态。 */
struct LocalSelection {
    /** 只允许选择一个条目时保存的业务键。 */
    single: Signal<Option<String>>,
    /** 是否允许同时选择多项。 */
    multiple: Signal<Vec<String>>,
}

/** 区分不选择、外部受控、单选和多选的值来源。 */
enum Selection {
    /** 不维护选中值。 */
    None,
    /** 由父级决定是否接受所选值。 */
    Controlled(/** 只读的外部选中项。 */ Binding<Option<String>>),
    /** 列表自己维护可取消的单选值。 */
    LocalSingle(/** 允许清空的局部单选值。 */ Signal<Option<String>>),
    /** 绑定外部单选值。 */
    Single(/** 由调用者持有的单选键。 */ Signal<String>),
    /** 绑定外部多选值。 */
    Multiple(/** 由调用者持有的多个选中键。 */ Signal<Vec<String>>),
}

/** 向列表行共享选择模型、交互回调、禁用条件与外观配置。 */
pub(crate) struct ListGroup {
    /** 当前使用的行为模式。 */
    pub(crate) mode: MinecraftListMode,
    /** 图标的逻辑边长。 */
    pub(crate) icon_size: f32,
    /** 当前使用的样式。 */
    pub(crate) style: MinecraftListStyle,
    /** 分隔线的绘制配置。 */
    pub(crate) divider: MinecraftListDivider,
    /** 是否显示选择指示器。 */
    pub(crate) show_indicator: bool,
    /** 选中项的标记方式。 */
    pub(crate) selection_style: MinecraftListSelectionStyle,
    /** 禁用条件，生效时拦截控件操作。 */
    pub(crate) disabled: Binding<bool>,
    /** 影响高度和留白的密度配置。 */
    pub(crate) density: Density,
    /** 列表项的逻辑高度。 */
    pub(crate) item_height: Option<f32>,
    /** 单项内容的内边距。 */
    pub(crate) item_padding: Option<Insets>,
    /** 选择标记所在的一侧。 */
    pub(crate) indicator_position: MinecraftIndicatorPosition,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::EventHandler<MinecraftListEvent>>,
    /** 当前选中的业务项。 */
    selection: Selection,
    /** 选中项变化后将列表事件送回应用。 */
    on_change: Option<crate::EventHandler<MinecraftListEvent>>,
}

impl ListGroup {
    /** 判断指定项是否处于当前选择中。 */
    pub(crate) fn selected(&self, value: &str) -> bool {
        match &self.selection {
            Selection::None => false,
            Selection::Controlled(binding) => binding.get().as_deref() == Some(value),
            Selection::LocalSingle(signal) => signal.get().as_deref() == Some(value),
            Selection::Single(signal) => signal.get() == value,
            Selection::Multiple(signal) => signal.get().iter().any(|item| item == value),
        }
    }

    /** 根据选择模式处理一次有效激活。 */
    pub(crate) fn activate(&self, value: &str, source: InputSource) {
        let changed = match self.mode {
            MinecraftListMode::None => false,
            MinecraftListMode::Single => !self.selected(value),
            MinecraftListMode::Multiple => true,
        };
        let selection = match &self.selection {
            Selection::Controlled(_) => vec![value.to_owned()],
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
        let event = || MinecraftListEvent {
            value: value.to_owned(),
            selection: selection.clone(),
            source,
        };
        if changed && let Some(callback) = &self.on_change {
            (callback.borrow_mut())(event());
        }
        if let Some(callback) = &self.on_activate {
            (callback.borrow_mut())(event());
        }
    }
}
