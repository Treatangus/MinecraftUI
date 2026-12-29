/*! 与内容面板组合的选项卡，支持横向和纵向键盘导航。 */

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Key, Layout, Node, Pointer, RangeInput, Rect, Signal, Sound, TextMetrics,
    ValueChange, VisualState,
};

use crate::minecraft_button::button_height;
use crate::minecraft_button_tabs::{MinecraftButtonTabsStyle, paint_button_tab};
use crate::minecraft_icon_frame::{IconSelectionTrail, paint_selection_icon};
use crate::ore_ui::{Bevel, label, paint_bevel, paint_framed, rect};
use crate::oreui_colors::{
    DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK, PRIMARY, PRIMARY_ACTIVE,
    SURFACE, SURFACE_LIGHT, TEXT,
};
use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};

/** 相邻页签的距离。 */
const TAB_GAP: f32 = 4.0;
/** 单个页签的标准高度。 */
const TAB_HEIGHT: f32 = 38.0;
/** 页签栏和内容面板之间的间距。 */
const PANEL_GAP: f32 = 10.0;
/** 标签文字到边界的距离。 */
const TEXT_INSET: f32 = 14.0;
/** 页签图标到正文的距离。 */
const ICON_GAP: f32 = 6.0;
/** 为页签关闭区域预留的宽度。 */
const CLOSE_WIDTH: f32 = 30.;
/** 标签栏分配每个标签宽度的方式。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum MinecraftTabWidthMode {
    /** 按各标签的内容确定宽度。 */
    #[default]
    Content,
    /** 为所有标签分配相同宽度。 */
    Equal,
}
/** 标签图标相对于文字的位置。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum MinecraftTabIconPosition {
    /** 放在文字起始侧。 */
    #[default]
    Leading,
    /** 放在文字末尾。 */
    Trailing,
}
/** 标签项在当前栏中的布局和视觉参数。 */
#[derive(Clone, Copy)]
struct TabAppearance {
    /** 图标相对标签文字的位置。 */
    icon_position: MinecraftTabIconPosition,
    /** 标签宽度的分配方式。 */
    width_mode: MinecraftTabWidthMode,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 内容区域的内边距。 */
    padding: f32,
    /** 标签溢出时是否允许沿主轴滚动。 */
    scrollable: bool,
}
impl Default for TabAppearance {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            icon_position: MinecraftTabIconPosition::Leading,
            width_mode: MinecraftTabWidthMode::Content,
            gap: TAB_GAP,
            padding: TEXT_INSET,
            scrollable: false,
        }
    }
}

/** 按标签值构建对应页面的内容节点。 */
pub(crate) type TabContent = Box<dyn Fn(&str) -> Vec<Node>>;

/** 标签栏的主轴方向。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTabsDirection {
    /** 沿水平方向排列。 */
    #[default]
    Horizontal,
    /** 沿垂直方向排列。 */
    Vertical,
}

/** 键盘焦点在标签间移动时的切换策略。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTabActivation {
    /** 方向键移动内部焦点后立即切换面板。 */
    #[default]
    Automatic,
    /** 方向键只移动内部焦点，Enter 或 Space 确认切换。 */
    Manual,
}

/** 两种选项卡共用的声明。`value` 在同一组选项内须唯一。 */
pub struct MinecraftTabItem {
    /** 控件当前的业务值。 */
    value: String,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<u32>,
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 图标的逻辑边长。 */
    icon_size: Option<f32>,
    /** 是否显示关闭入口。 */
    closable: Binding<bool>,
    /** 是否显示当前内容。 */
    visible: Binding<bool>,
}

impl MinecraftTabItem {
    /** 按业务值和显示标签创建标签页。 */
    pub fn new(value: impl Into<String>, label: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled: false.into(),
            color: None,
            icon: None,
            icon_size: None,
            closable: false.into(),
            visible: true.into(),
        }
    }

    /** 关闭按钮仅提交请求，应用决定何时从 items 移除页面或将 visible 设为 false。 */
    pub fn closable(mut self, closable: impl Into<Binding<bool>>) -> Self {
        self.closable = closable.into();
        self
    }
    /** 设置是否显示标签项。 */
    pub fn visible(mut self, visible: impl Into<Binding<bool>>) -> Self {
        self.visible = visible.into();
        self
    }
    /** 设置面向用户的标签文案。 */
    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 按钮选项卡使用的自定义底色。 */
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /** 为普通或按钮选项卡添加图标。按钮选项卡可另行启用图标轨迹。 */
    pub fn icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /** 覆盖所在选项卡组的图标边长。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }
}

/** 通过稳定业务值关联标签项和对应内容的标签栏。 */
pub struct MinecraftTabs {
    /** 此次挂载所使用的控件声明。 */
    props: TabsProps,
    /** 内容排列方向。 */
    direction: MinecraftTabsDirection,
    /** 标签焦点移动后的激活策略。 */
    activation: MinecraftTabActivation,
    /** 导航区域可使用的逻辑宽度。 */
    nav_width: f32,
    /** 负责构建内部内容的声明。 */
    content: Option<TabContent>,
}

/** 两种选项卡复用相同的条目、焦点、绑定及内容生命周期。 */
macro_rules! tab_properties {
    () => {
        /** 提供按显示顺序排列的条目。 */
        pub fn items(mut self, items: Vec<MinecraftTabItem>) -> Self {
            self.props.items = items;
            self
        }

        /** 选择焦点移到新标签时是否立即切换。 */
        pub fn activation(mut self, activation: MinecraftTabActivation) -> Self {
            self.activation = activation;
            self
        }

        /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
        pub fn font_size(mut self, size: f32) -> Self {
            self.props.set_font_size(size);
            self
        }

        /** 设置本组选项的默认图标边长。 */
        pub fn icon_size(mut self, size: f32) -> Self {
            self.props.set_icon_size(size);
            self
        }

        /** 禁用后保留布局，阻止用户操作。 */
        pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
            self.props.disabled = disabled.into();
            self
        }

        /** 双向绑定选中值，写入时保留原信号身份。 */
        pub fn bind_selection(mut self, selection: impl Into<Signal<String>>) -> Self {
            self.props.selection = Some(selection.into());
            self
        }

        /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
        pub fn on_change(mut self, callback: impl FnMut(ValueChange<String>) + 'static) -> Self {
            self.props.on_change = Some(Rc::new(RefCell::new(callback)));
            self
        }

        /** 只为当前选中的值建立内容区，切换后旧面板随子树卸载。 */
        pub fn content(mut self, compose: impl Fn(&str) -> Vec<Node> + 'static) -> Self {
            self.content = Some(Box::new(compose));
            self
        }
    };
}
pub(super) use tab_properties;

impl MinecraftTabs {
    /** 按条目顺序创建选项卡。 */
    pub fn new(items: Vec<MinecraftTabItem>) -> Self {
        Self {
            props: TabsProps::new(items),
            direction: MinecraftTabsDirection::Horizontal,
            activation: MinecraftTabActivation::Automatic,
            nav_width: 160.0,
            content: None,
        }
    }

    tab_properties!();

    /** 请求关闭对应标签，是否移除由调用方决定。 */
    pub fn on_close_request(mut self, handler: impl FnMut(String) + 'static) -> Self {
        self.props.close = Some(Rc::new(RefCell::new(handler)));
        self
    }
    /** 设置标签宽度分配策略。 */
    pub fn width_mode(mut self, width_mode: MinecraftTabWidthMode) -> Self {
        self.props.look.width_mode = width_mode;
        self
    }
    /** 设置标签图标相对文字的位置。 */
    pub fn icon_position(mut self, icon_position: MinecraftTabIconPosition) -> Self {
        self.props.look.icon_position = icon_position;
        self
    }
    /** 设置相邻条目之间的间距。 */
    pub fn item_gap(mut self, item_gap: f32) -> Self {
        if item_gap.is_finite() {
            self.props.look.gap = item_gap.max(0.)
        }
        self
    }
    /** 配置单个条目的内边距。 */
    pub fn item_padding(mut self, item_padding: f32) -> Self {
        if item_padding.is_finite() {
            self.props.look.padding = item_padding.max(0.)
        }
        self
    }
    /** 允许标签过多时沿主轴滚动。 */
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.props.look.scrollable = scrollable;
        self
    }
    /** 选择标签栏的排列方向。 */
    pub fn direction(mut self, direction: MinecraftTabsDirection) -> Self {
        self.direction = direction;
        self
    }

    /** 设置纵向选项栏宽度。 */
    pub fn nav_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.nav_width = width;
        }
        self
    }
}

impl Component for MinecraftTabs {
    /** 将选项卡的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let vertical = self.direction == MinecraftTabsDirection::Vertical;
        let strip = self
            .props
            .strip(context, vertical, self.activation, TabStyle::Plain);
        let active = strip.model.active_value().map(str::to_owned);
        let mut children = vec![Node::component(
            "tablist",
            Layout {
                width: vertical.then_some(self.nav_width),
                ..Layout::default()
            },
            strip,
        )];
        if let Some(value) = active {
            let content = self
                .content
                .as_ref()
                .map_or_else(Vec::new, |compose| compose(&value));
            children.push(Node::component_with_children(
                format!("panel:{value}"),
                Layout {
                    padding: Some(16.0.into()),
                    ..Layout::default()
                },
                TabsPanel,
                0.0,
                content,
            ));
        }
        if vertical {
            children = vec![Node::row(
                "vertical",
                Layout::default(),
                PANEL_GAP,
                children,
            )];
        }
        Element::from(Rect::new(0.0)).with_children(PANEL_GAP, children)
    }
}

/** 普通标签栏和按钮标签栏共用的声明配置。 */
pub(crate) struct TabsProps {
    /** 按声明顺序排列的项目。 */
    pub(crate) items: Vec<MinecraftTabItem>,
    /** 向宿主发起标签关闭请求的回调。 */
    close: Option<crate::EventHandler<String>>,
    /** 标签的排版与外观配置。 */
    look: TabAppearance,
    /** 禁用条件，生效时拦截控件操作。 */
    pub(crate) disabled: Binding<bool>,
    /** 当前选中的业务项。 */
    pub(crate) selection: Option<Signal<String>>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    pub(crate) on_change: Option<crate::ChangeHandler<String>>,
    /** 控件的逻辑尺寸。 */
    size: f32,
    /** 图标的逻辑边长。 */
    icon_size: f32,
}

/** 保存标签集合变动前的可用选择。 */
struct TabHistory {
    /** 未提供外部绑定时保存的本地值。 */
    local: Signal<String>,
    /** 上次声明仍可见的标签业务键。 */
    previous: Vec<String>,
}

impl TabsProps {
    /** 从标签配置创建标签栏的初始声明。 */
    pub(crate) fn new(items: Vec<MinecraftTabItem>) -> Self {
        Self {
            items,
            close: None,
            look: TabAppearance::default(),
            disabled: false.into(),
            selection: None,
            on_change: None,
            size: 16.0,
            icon_size: DEFAULT_ICON_SIZE,
        }
    }

    /** 只接收有效的逻辑字号。 */
    pub(crate) fn set_font_size(&mut self, size: f32) {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
    }

    /** 校验并保存图标的逻辑尺寸。 */
    pub(crate) fn set_icon_size(&mut self, size: f32) {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
    }

    /** 生成标签导航栏及其交互模型。 */
    pub(crate) fn strip(
        &self,
        context: &mut ComponentContext<'_>,
        vertical: bool,
        activation: MinecraftTabActivation,
        style: TabStyle,
    ) -> TabStrip {
        let local = context.state(|| TabHistory {
            local: Signal::new(String::new()),
            previous: Vec::new(),
        });
        let selection = self
            .selection
            .clone()
            .unwrap_or_else(|| local.local.clone());
        let current = selection.get();
        let has_button_style = matches!(style, TabStyle::Button { .. });
        let font_size = context.font_size(self.size);
        let metrics = context.inherited::<TextMetrics>();
        let tab_height = if has_button_style {
            button_height(font_size)
        } else {
            (font_size + 18.0).max(TAB_HEIGHT)
        };
        let items: Vec<_> = self
            .items
            .iter()
            .filter(|item| item.visible.get())
            .map(|item| {
                let label = item.label.get();
                let label_width =
                    TextMetrics::measure_with(metrics.as_deref(), &label, font_size, f32::INFINITY)
                        .width()
                        .ceil();
                let icon = item
                    .icon
                    .as_ref()
                    .map(Binding::get)
                    .filter(|name| !name.trim().is_empty());
                let icon_size = item.icon_size.unwrap_or(self.icon_size).min(tab_height);
                let icon_width = if icon.is_some() {
                    icon_size + if label.is_empty() { 0.0 } else { ICON_GAP }
                } else {
                    0.0
                };
                let closable = self.close.is_some() && item.closable.get();
                let extras = if closable { CLOSE_WIDTH } else { 0. };
                ResolvedTab {
                    closable,
                    value: item.value.clone(),
                    label,
                    disabled: item.disabled.get(),
                    color: item.color,
                    icon,
                    icon_size,
                    label_width: label_width + 1.,
                    preferred_width: (label_width + 1. + icon_width + self.look.padding * 2.0)
                        .max(52.0)
                        + extras,
                }
            })
            .collect();
        let first_enabled = items.iter().position(|item| !item.disabled);
        let history = context.state(|| TabHistory {
            local: Signal::new(String::new()),
            previous: Vec::new(),
        });
        let old_index = history.previous.iter().position(|v| *v == current);
        let removed = old_index.is_some() && !items.iter().any(|i| i.value == current);
        /* 活动项关闭时优先选它右侧仍存在的可用项，再向左回退。单纯重排保留原值。 */
        let neighbor = if removed {
            old_index.and_then(|index| {
                history.previous[index + 1..]
                    .iter()
                    .chain(history.previous[..index].iter().rev())
                    .find_map(|key| items.iter().position(|i| !i.disabled && i.value == *key))
            })
        } else {
            None
        };
        let active = items
            .iter()
            .position(|i| !i.disabled && i.value == current)
            .or(neighbor)
            .or_else(|| {
                (removed || current.is_empty() && (has_button_style || self.selection.is_none()))
                    .then_some(first_enabled)
                    .flatten()
            });
        history.previous = items.iter().map(|item| item.value.clone()).collect();
        if removed || (current.is_empty() && self.selection.is_none() && active.is_some()) {
            let next = active.map(|i| items[i].value.clone()).unwrap_or_default();
            let output = selection.clone();
            context.effect(
                "reconcile-selection",
                (current.clone(), next.clone()),
                move || {
                    if output.peek() == current {
                        output.set(next);
                    }
                    || {}
                },
            );
        }
        TabStrip {
            model: Rc::new(TabModel {
                items,
                active,
                first_enabled,
                selection,
                on_change: self.on_change.clone(),
                close: self.close.clone(),
            }),
            disabled: self.disabled.clone(),
            activation,
            geometry: StripGeometry {
                vertical,
                style,
                font_size,
                tab_height,
                look: self.look,
                offset: 0.,
            },
        }
    }
}

/** 解析可见性和禁用条件后的标签项。 */
struct ResolvedTab {
    /** 是否显示关闭入口。 */
    closable: bool,
    /** 控件当前的业务值。 */
    value: String,
    /** 展示给用户的标签。 */
    label: String,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<u32>,
    /** 用于展示的图标资源。 */
    icon: Option<String>,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 标签文字所需的自然宽度。 */
    label_width: f32,
    /** 标签的期望宽度。 */
    preferred_width: f32,
}

/** 统一当前选择和用户提出的切换请求。 */
pub(crate) struct TabModel {
    /** 向宿主发起标签关闭请求的回调。 */
    close: Option<crate::EventHandler<String>>,
    /** 按声明顺序排列的项目。 */
    items: Vec<ResolvedTab>,
    /** 当前活动项或焦点状态。 */
    active: Option<usize>,
    /** 第一个允许选择的标签位置。 */
    first_enabled: Option<usize>,
    /** 当前选中的业务项。 */
    selection: Signal<String>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<String>>,
}

impl TabModel {
    /** 返回当前有效标签的业务值。 */
    pub(crate) fn active_value(&self) -> Option<&str> {
        self.active.map(|index| self.items[index].value.as_str())
    }

    /** 为键盘导航确定起始标签位置。 */
    fn cursor(&self, value: Option<&str>) -> Option<usize> {
        value
            .and_then(|value| {
                self.items
                    .iter()
                    .position(|item| !item.disabled && item.value == value)
            })
            .or(self.active)
            .or(self.first_enabled)
    }

    /** 验证标签可关闭后向应用发送关闭请求。 */
    fn request_close(&self, index: usize) -> bool {
        let item = &self.items[index];
        if !item.closable || item.disabled {
            return false;
        }
        if let Some(close) = &self.close {
            (close.borrow_mut())(item.value.clone());
            true
        } else {
            false
        }
    }
    /** 提交有效的标签选择并通知输入来源。 */
    fn commit(&self, index: usize, source: InputSource) -> bool {
        let item = &self.items[index];
        if self.active == Some(index) || item.disabled {
            return false;
        }
        let old_value = self.selection.get();
        let new_value = item.value.clone();
        if !self.selection.set(new_value.clone()) {
            return false;
        }
        if let Some(callback) = &self.on_change {
            (callback.borrow_mut())(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
        true
    }
}

/** 区分普通标签和按钮式标签。 */
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabStyle {
    /** 普通标签页外观。 */
    Plain,
    /** 按钮组外观。 */
    Button {
        /** 当前使用的样式。 */
        style: MinecraftButtonTabsStyle,
        /** 是否在选中图标变化时绘制过渡轨迹。 */
        icon_selection_trail: bool,
    },
}

/** 安排标签顺序、键盘导航和溢出滚动。 */
pub(crate) struct TabStrip {
    /** 协调当前值与操作的状态模型。 */
    pub(crate) model: Rc<TabModel>,
    /** 标签的位置、宽度及滚动范围。 */
    geometry: StripGeometry,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 标签焦点移动后的激活策略。 */
    activation: MinecraftTabActivation,
}

/** 保存标签栏滚动和内部焦点状态。 */
struct StripState {
    /** 当前编辑或导航位置。 */
    cursor: Signal<Option<String>>,
    /** 按下时的外观。 */
    pressed: RefCell<Option<String>>,
    /** 按下关闭按钮时记录的标签。 */
    pressed_close: Cell<bool>,
    /** 沿当前主轴的逻辑偏移。 */
    offset: Cell<f32>,
    /** 需要滚动到可见区域内的标签。 */
    reveal: Cell<bool>,
    /** 正在进行的指针拖动。 */
    drag: Cell<Option<(f32, f32)>>,
    /** 图标选择过程中的动画状态。 */
    icon_trail: RefCell<IconSelectionTrail>,
}

impl Component for TabStrip {
    /** 为页签条维护键盘导航位置与选择状态。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let state = context
            .state(|| {
                Rc::new(StripState {
                    cursor: Signal::new(None),
                    pressed: RefCell::new(None),
                    pressed_close: Cell::new(false),
                    offset: Cell::new(0.),
                    reveal: Cell::new(true),
                    drag: Cell::new(None),
                    icon_trail: RefCell::default(),
                })
            })
            .clone();
        let cursor = self.model.cursor(state.cursor.get().as_deref());
        let no_enabled = self.model.first_enabled.is_none();
        let is_disabled = self.disabled.get();
        let trail_enabled = matches!(
            self.geometry.style,
            TabStyle::Button {
                icon_selection_trail: true,
                ..
            }
        );
        /* 静态图标仍照常绘制，只有启用动画的可用选项会注册白线动画。 */
        let active_icon = self
            .model
            .active
            .map(|index| &self.model.items[index])
            .filter(|item| trail_enabled && !is_disabled && item.icon.is_some());
        state
            .icon_trail
            .borrow_mut()
            .select(active_icon.map(|item| item.value.as_str()));
        let disabled = self.disabled.clone();
        let input_disabled = Binding::derive(move || no_enabled || disabled.get());
        let mut face = Element::new(StripFace {
            model: self.model.clone(),
            geometry: self.geometry,
            cursor,
            disabled: is_disabled,
            state: state.clone(),
        })
        .track_pointer();
        if let Some(index) = cursor {
            face = face
                .with_accessibility_label(self.model.items[index].label.clone())
                .with_accessibility_checked(Some(self.model.active == Some(index)));
        }
        if active_icon.is_some() {
            let state = state.clone();
            face = face.with_animation(move |now| state.icon_trail.borrow_mut().advance(now));
        }

        let activate = {
            let model = self.model.clone();
            let state = state.clone();
            Activation::button(input_disabled.clone(), move |source| {
                let target = model.cursor(state.cursor.get().as_deref())?;
                model.commit(target, source).then_some(Sound::Click)
            })
        };
        let pointer = {
            let model = self.model.clone();
            let geometry = self.geometry;
            let state = state.clone();
            move |bounds: Bounds, pointer, _, source| {
                let geom = geometry.scrolled(&model.items, bounds, state.offset.get());
                let hit = |x, y| {
                    geom.tab_bounds(&model.items, bounds)
                        .enumerate()
                        .find(|(_, slot)| bounds.contains(x, y) && slot.contains(x, y))
                        .map(|(i, slot)| {
                            (
                                i,
                                model.items[i].closable && close_area(slot).contains(x, y),
                            )
                        })
                };
                match pointer {
                    Pointer::Down { x, y } => {
                        let target = hit(x, y).filter(|(i, _)| !model.items[*i].disabled);
                        state
                            .pressed
                            .replace(target.map(|(i, _)| model.items[i].value.clone()));
                        state
                            .pressed_close
                            .set(target.is_some_and(|(_, close)| close));
                        if geom.scrollable() {
                            state.drag.set(Some((x, geom.offset)));
                        }
                        (target.is_some(), None)
                    }
                    Pointer::Move { x, .. } => {
                        if let Some((origin, offset)) = state.drag.get()
                            && (x - origin).abs() > 5.
                        {
                            state.pressed.take();
                            state.reveal.set(false);
                            state.offset.set(
                                geom.scrolled(&model.items, bounds, offset + origin - x)
                                    .offset,
                            );
                            return (true, None);
                        }
                        (false, None)
                    }
                    Pointer::Up { x, y } => {
                        state.drag.set(None);
                        let pressed = state.pressed.take();
                        let Some((i, close)) = hit(x, y).filter(|(i, close)| {
                            pressed.as_deref() == Some(model.items[*i].value.as_str())
                                && *close == state.pressed_close.get()
                        }) else {
                            return (false, None);
                        };
                        if close {
                            return (true, model.request_close(i).then_some(Sound::Click));
                        }
                        state.cursor.set(Some(model.items[i].value.clone()));
                        state.reveal.set(true);
                        let changed = model.commit(i, source);
                        (true, changed.then_some(Sound::Click))
                    }
                    Pointer::Cancel => {
                        state.drag.set(None);
                        (state.pressed.take().is_some(), None)
                    }
                    Pointer::Scroll { delta_y } if geom.scrollable() => {
                        state.reveal.set(false);
                        let offset = geom
                            .scrolled(&model.items, bounds, geom.offset + delta_y)
                            .offset;
                        state.offset.set(offset);
                        (geom.offset != offset, None)
                    }
                    Pointer::Scroll { .. } => (false, None),
                }
            }
        };
        let key = {
            let model = self.model.clone();
            let vertical = self.geometry.vertical;
            let activation = self.activation;
            move |key, source| {
                let Some(start) = model.cursor(state.cursor.get().as_deref()) else {
                    return false;
                };
                if key == Key::Delete {
                    return model.request_close(start);
                }
                let Some(index) = next_tab(&model.items, start, vertical, key) else {
                    return false;
                };
                state.reveal.set(true);
                let moved = state.cursor.set(Some(model.items[index].value.clone()));
                if activation == MinecraftTabActivation::Automatic {
                    model.commit(index, source)
                } else {
                    moved
                }
            }
        };
        let key_sound =
            (self.activation == MinecraftTabActivation::Automatic).then_some(Sound::Click);
        face.with_activation(activate)
            .with_range_input(RangeInput::new(
                input_disabled,
                true,
                pointer,
                key,
                key_sound,
            ))
    }
}

/** 根据键盘按键和排列方向查找应获得焦点的页签。 */
fn next_tab(items: &[ResolvedTab], start: usize, vertical: bool, key: Key) -> Option<usize> {
    match key {
        Key::Home => items.iter().position(|item| !item.disabled),
        Key::End => items.iter().rposition(|item| !item.disabled),
        Key::Left | Key::Right if !vertical => adjacent(items, start, key == Key::Right),
        Key::Up | Key::Down if vertical => adjacent(items, start, key == Key::Down),
        _ => None,
    }
}

/** 循环查找指定方向的下一个可用页签。 */
fn adjacent(items: &[ResolvedTab], start: usize, forward: bool) -> Option<usize> {
    let mut index = start;
    for _ in items {
        index = if forward {
            (index + 1) % items.len()
        } else {
            (index + items.len() - 1) % items.len()
        };
        if !items[index].disabled {
            return Some(index);
        }
    }
    None
}

/** 计算标签宽度、位置和可见范围。 */
#[derive(Clone, Copy)]
struct StripGeometry {
    /** 是否沿纵轴排列。 */
    vertical: bool,
    /** 当前使用的样式。 */
    style: TabStyle,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 单个标签的逻辑高度。 */
    tab_height: f32,
    /** 标签的排版与外观配置。 */
    look: TabAppearance,
    /** 沿当前主轴的逻辑偏移。 */
    offset: f32,
}

/** 计算页签中关闭操作的命中区域。 */
fn close_area(area: Bounds) -> Bounds {
    let width = CLOSE_WIDTH.min(area.width * 0.5);
    Bounds {
        x: area.x + area.width - width,
        width,
        ..area
    }
}
impl StripGeometry {
    /** 判断溢出标签能否沿主轴滚动。 */
    fn scrollable(self) -> bool {
        self.look.scrollable && !self.vertical && self.style == TabStyle::Plain
    }
    /** 按当前滚动量换算标签范围。 */
    fn scrolled(mut self, items: &[ResolvedTab], bounds: Bounds, offset: f32) -> Self {
        self.offset = 0.;
        if self.scrollable() {
            let right = self
                .tab_bounds(items, bounds)
                .last()
                .map_or(bounds.x, |b| b.x + b.width);
            self.offset = offset.clamp(0., (right - bounds.x - bounds.width).max(0.));
        }
        self
    }
    /** 返回指定标签在栏内的逻辑边界。 */
    fn tab_bounds(
        self,
        items: &[ResolvedTab],
        bounds: Bounds,
    ) -> impl Iterator<Item = Bounds> + '_ {
        let count = items.len();
        let gap = if self.style == TabStyle::Plain {
            self.look.gap
        } else {
            0.0
        };
        let primary = if self.vertical {
            bounds.height
        } else {
            bounds.width
        };
        let usable = (primary - gap * count.saturating_sub(1) as f32).max(0.0);
        let requested = items.iter().map(|item| item.preferred_width).sum::<f32>();
        let equal = usable / count.max(1) as f32;
        let mut start = -self.offset;
        let widest = items.iter().map(|i| i.preferred_width).fold(0., f32::max);
        items.iter().map(move |item| {
            let extent = if self.vertical {
                self.tab_height.min(equal)
            } else if self.look.width_mode == MinecraftTabWidthMode::Equal {
                if self.scrollable() {
                    equal.max(widest)
                } else {
                    equal
                }
            } else if matches!(self.style, TabStyle::Button { .. })
                || (!self.scrollable() && requested > usable)
            {
                equal
            } else {
                item.preferred_width
            };
            let area = if self.vertical {
                Bounds {
                    y: bounds.y + start,
                    height: extent,
                    ..bounds
                }
            } else {
                Bounds {
                    x: bounds.x + start,
                    width: extent,
                    ..bounds
                }
            };
            start += extent + gap;
            area
        })
    }
}

/** 绘制标签栏背景和选中指示。 */
struct StripFace {
    /** 协调当前值与操作的状态模型。 */
    model: Rc<TabModel>,
    /** 标签的位置、宽度及滚动范围。 */
    geometry: StripGeometry,
    /** 当前编辑或导航位置。 */
    cursor: Option<usize>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
    /** 挂载期间保留的交互状态。 */
    state: Rc<StripState>,
}

impl ElementExt for StripFace {
    /** 根据页签数量和排列方向计算页签条高度。 */
    fn height(&self) -> f32 {
        let count = self.model.items.len();
        if self.geometry.vertical {
            self.geometry.tab_height * count as f32
                + self.geometry.look.gap * count.saturating_sub(1) as f32
        } else if count == 0 {
            0.0
        } else {
            self.geometry.tab_height
        }
    }

    /** 绘制页签内容、选中效果和可关闭区域。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let items = &self.model.items;
        let mut geometry = self
            .geometry
            .scrolled(items, bounds, self.state.offset.get());
        if geometry.scrollable()
            && self.state.reveal.replace(false)
            && let Some(i) = self.cursor
            && let Some(slot) = geometry.tab_bounds(items, bounds).nth(i)
        {
            let adjustment = if slot.x < bounds.x {
                slot.x - bounds.x
            } else {
                (slot.x + slot.width - bounds.x - bounds.width).max(0.)
            };
            geometry = geometry.scrolled(items, bounds, geometry.offset + adjustment);
        }
        self.state.offset.set(geometry.offset);
        out.push(Command::PushClip(bounds));
        let pressed = self.state.pressed.borrow();
        let icon_trail = self.state.icon_trail.borrow();
        for (index, (item, area)) in items
            .iter()
            .zip(geometry.tab_bounds(items, bounds))
            .enumerate()
        {
            if area.x + area.width <= bounds.x || area.x >= bounds.x + bounds.width {
                continue;
            }
            let over_close = item.closable
                && state
                    .pointer
                    .is_some_and(|(x, y)| close_area(area).contains(x, y));
            let disabled = self.disabled || item.disabled;
            let visual = TabVisual {
                selected: self.model.active == Some(index),
                focused: !disabled && state.focused && self.cursor == Some(index),
                hovered: !over_close
                    && !disabled
                    && state.pointer.is_some_and(|(x, y)| area.contains(x, y)),
                press: if (!self.state.pressed_close.get()
                    && pressed.as_deref() == Some(item.value.as_str()))
                    || (pressed.is_none() && state.focused && self.cursor == Some(index))
                {
                    state.press
                } else {
                    0.0
                },
                disabled,
                color: item.color,
            };
            let (body, color) = match self.geometry.style {
                TabStyle::Plain => paint_plain_tab(out, area, visual),
                TabStyle::Button { style, .. } => {
                    paint_button_tab(out, area, visual, index != 0, style)
                }
            };
            let mut body = body;
            if item.closable {
                let hit = close_area(area);
                let b = Bounds {
                    height: body.height,
                    ..hit
                };
                if over_close && !disabled {
                    rect(out, b.x, b.y, b.width, b.height, 0xff9d3732);
                }
                label(out, "×", b, geometry.font_size + 2., color, true);
                body.width = (body.width - b.width).max(0.);
            }
            let body = Insets::new(
                self.geometry.look.padding.min(body.width * 0.15),
                0.0,
                self.geometry.look.padding.min(body.width * 0.15),
                0.0,
            )
            .apply(body);
            let font_size = self.geometry.font_size;
            if let Some(icon) = &item.icon {
                paint_icon_tab(out, body, item, icon, geometry, color, &icon_trail);
            } else {
                label(out, &item.label, body, font_size, color, true);
            }
        }
        out.push(Command::PopClip);
    }
}

/** 绘制带图标的页签内容。 */
fn paint_icon_tab(
    out: &mut Vec<Command>,
    bounds: Bounds,
    item: &ResolvedTab,
    icon: &str,
    geometry: StripGeometry,
    color: u32,
    trail: &IconSelectionTrail,
) {
    let font_size = geometry.font_size;
    let position = geometry.look.icon_position;
    let side = item.icon_size.min(bounds.width).min(bounds.height);
    if side <= 0.0 {
        return;
    }
    let label_width = item.label_width.min(bounds.width - side - ICON_GAP);
    let (label_width, gap) = if label_width >= font_size * 0.5 {
        (label_width, ICON_GAP)
    } else {
        (0.0, 0.0)
    };
    /* 将图标和文字作为一组居中，窄选项仍留出完整图标的位置。 */
    let start = bounds.x + (bounds.width - side - gap - label_width) * 0.5;
    let icon_bounds = Bounds {
        x: start
            + if position == MinecraftTabIconPosition::Trailing {
                label_width + gap
            } else {
                0.
            },
        y: bounds.y + (bounds.height - side) * 0.5,
        width: side,
        height: side,
    };
    paint_selection_icon(out, icon_bounds, icon, color, trail, &item.value);
    let label_bounds = Bounds {
        x: if position == MinecraftTabIconPosition::Trailing {
            start
        } else {
            icon_bounds.x + side + gap
        },
        width: label_width,
        ..bounds
    };
    label(out, &item.label, label_bounds, font_size, color, false);
}

/** 单个标签的文字、图标和交互状态。 */
#[derive(Clone, Copy)]
pub(crate) struct TabVisual {
    /** 当前选中状态。 */
    pub(crate) selected: bool,
    /** 当前是否拥有输入焦点。 */
    pub(crate) focused: bool,
    /** 指针是否停留在这个标签上。 */
    pub(crate) hovered: bool,
    /** 对应按压操作的状态。 */
    pub(crate) press: f32,
    /** 禁用条件，生效时拦截控件操作。 */
    pub(crate) disabled: bool,
    /** 前景或表面的颜色覆盖值。 */
    pub(crate) color: Option<u32>,
}

/** 绘制普通文本页签及其状态。 */
fn paint_plain_tab(out: &mut Vec<Command>, bounds: Bounds, visual: TabVisual) -> (Bounds, u32) {
    let depth = if visual.press > 0.5 { 0.0 } else { 4.0 };
    let (face, shadow, border, text) = if visual.disabled {
        (DISABLED_FACE, DISABLED_SHADOW, DISABLED_EDGE, DISABLED_TEXT)
    } else if visual.selected {
        (PRIMARY, PRIMARY_ACTIVE, INK, TEXT)
    } else if visual.press > 0.5 {
        (SURFACE, SURFACE, INK, TEXT)
    } else if visual.hovered {
        (0xff8c8d90, SURFACE, INK, TEXT)
    } else {
        (SURFACE_LIGHT, SURFACE, INK, TEXT)
    };
    let bevel = if visual.disabled {
        Bevel::flat(face)
    } else {
        Bevel::highlighted(face, 20, 10)
    };
    paint_framed(
        out,
        bounds,
        bevel,
        if visual.focused { TEXT } else { border },
        (depth, shadow),
    );
    (
        Bounds {
            height: (bounds.height - depth).max(0.0),
            ..bounds
        },
        text,
    )
}

/** 挂载与选中业务值关联的内容。 */
struct TabsPanel;

impl Component for TabsPanel {
    /** 为当前页签的内容提供面板表面。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(TabsPanel)
    }
}

impl ElementExt for TabsPanel {
    /** 为页签正文预留默认显示高度。 */
    fn height(&self) -> f32 {
        80.0
    }

    /** 绘制页签正文的立体面板。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        paint_bevel(out, bounds, Bevel::flat(SURFACE));
    }
}
