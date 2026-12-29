/*! 布局约束、节点声明和挂载树的共享状态。测量、摆放和绘制共用同一份几何数据。 */

/** 行和列共用的主轴分布与交叉轴对齐。 */
mod alignment;
/** OreUI 标准外框的边线选择和相邻边合并策略。 */
mod border;
/** 供自定义宿主使用的列布局构造器。 */
mod column;
/** 按需列表的索引、测量与滚动锚点。固定尺寸无需分配逐项尺寸表，变高列表使用树状数组。 */
mod lazy;
/** 声明式尺寸。百分比以父容器去除内边距后的可用尺寸为基准。 */
mod length;
pub use alignment::{CrossAxisAlignment, MainAxisAlignment};
pub use border::{BorderCollapse, BorderEdges, BorderFrame};
pub use column::Column;
pub use lazy::{
    ItemWindow, LazyColumn, LazyList, LazyRow, ScrollAnchor, ScrollController, VirtualItems,
};
pub use length::Length;

/** 按测量结果摆放普通内容和浮层，计算裁剪、滚动与命中区域。 */
mod arrange;
/** 在布局坐标中判断相邻外框，滚动和按压直接复用上次布局的结果。 */
mod borders;
/** 按需读取挂载树。检查结果不含句柄、文本值、用户对象或回调。 */
#[cfg(feature = "inspector")]
pub(crate) mod inspect;
/** 根据布局约束、文字度量和可见性测量节点，处理行分配与换行。 */
mod measure;
/** 为声明分配挂载状态，按同级身份复用更新或移除子节点。 */
mod mount;
/** 按可见范围录制图元、层级变换、裁剪与滚动前景。 */
mod paint;
/** 遍历已摆放的控件，查询命中路径、语义节点和提示文字。 */
mod query;

use crate::component::ContextValues;
use crate::component::element::MountedElement;
use crate::input::focus::FocusRegistration;
use crate::{
    Binding, Bounds, Component, Control, Element, Floating, FrameObserver, HitTest, Scene, Signal,
};
use mount::{unpack_element, validate_children};
use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/** 容器背景轮廓在每条边占用的逻辑厚度。 */
const BACKDROP_BORDER_WIDTH: f32 = 1.0;

/** 按左、上、右、下四边表示逻辑像素间距。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /** 左侧逻辑距离。 */
    pub left: f32,
    /** 上侧逻辑距离。 */
    pub top: f32,
    /** 右侧逻辑距离。 */
    pub right: f32,
    /** 下侧逻辑距离。 */
    pub bottom: f32,
}

impl Insets {
    /** 按左、上、右、下指定非负距离，无效值按零处理。 */
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left: length(left),
            top: length(top),
            right: length(right),
            bottom: length(bottom),
        }
    }

    /** 对直接填写的四条边统一执行长度校验。 */
    fn normalized(self) -> Self {
        Self::new(self.left, self.top, self.right, self.bottom)
    }

    /** 从给定矩形内扣除各边距离，剩余宽高最小为零。 */
    pub fn apply(self, bounds: Bounds) -> Bounds {
        Bounds {
            x: bounds.x + self.left,
            y: bounds.y + self.top,
            width: (bounds.width - self.left - self.right).max(0.0),
            height: (bounds.height - self.top - self.bottom).max(0.0),
        }
    }
}

impl From<f32> for Insets {
    /** 四条边使用同一个非负距离。 */
    fn from(value: f32) -> Self {
        Self::new(value, value, value, value)
    }
}

impl From<(f32, f32)> for Insets {
    /** 分别用水平和垂直两个距离生成四边留白。 */
    fn from((horizontal, vertical): (f32, f32)) -> Self {
        Self::new(horizontal, vertical, horizontal, vertical)
    }
}

impl From<(f32, f32, f32, f32)> for Insets {
    /** 按左、上、右、下的顺序使用四个距离。 */
    fn from((left, top, right, bottom): (f32, f32, f32, f32)) -> Self {
        Self::new(left, top, right, bottom)
    }
}

/** 布局使用逻辑像素。未指定宽度时占用父容器分配的可用宽度。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layout {
    /** 显式逻辑宽度，未指定时按父级的横向分配决定。 */
    pub width: Option<f32>,
    /** 显式逻辑高度，未指定时允许内容参与测量。 */
    pub height: Option<f32>,
    /** 非固定尺寸在父级完成测量后解析。固定尺寸仍由 width 和 height 持有。 */
    pub width_rule: Option<Length>,
    /** 需要在父级分配可用高度后解析的纵向尺寸规则。 */
    pub height_rule: Option<Length>,
    /** 沿主轴分配尚未占用的空间。 */
    pub justify: MainAxisAlignment,
    /** 在交叉轴定位或拉伸子内容。 */
    pub align: CrossAxisAlignment,
    /** 布局可接受的最小宽度。 */
    pub min_width: Option<f32>,
    /** 布局可接受的最小高度。 */
    pub min_height: Option<f32>,
    /** 布局可接受的最大宽度。 */
    pub max_width: Option<f32>,
    /** 布局可接受的最大高度。 */
    pub max_height: Option<f32>,
    /** 内容宽度相对于高度的比例。 */
    pub aspect_ratio: Option<f32>,
    /** 最终份额按剩余空间计算，显式份额不累加固有宽度。 */
    pub weight: Option<f32>,
    /** 有剩余主轴空间时的分配权重。 */
    pub flex_grow: Option<f32>,
    /** 空间不足时相对于基础尺寸的收缩权重。 */
    pub flex_shrink: Option<f32>,
    /** 横向空间不足时允许把后续子项排到下一行。 */
    pub wrap: bool,
    /** 节点外额外占用的四边距离。 */
    pub margin: Insets,
    /** 节点内部为内容预留的距离。 */
    pub padding: Option<Insets>,
    /** 允许保留的外框边线。 */
    pub border_edges: BorderEdges,
    /** 本层是否与相邻节点共享重合轮廓。 */
    pub border_collapse: BorderCollapse,
}

impl Layout {
    /** 判断当前规则是否能约束内容高度。 */
    pub fn has_bounded_height(self) -> bool {
        self.height.is_some() || self.height_rule.is_some_and(|rule| rule != Length::Auto)
    }

    /** 按逻辑长度、百分比或自动规则替换当前宽度。 */
    pub fn with_width(mut self, width: impl Into<Length>) -> Self {
        (self.width, self.width_rule) = split_length(width.into());
        self
    }

    /** 按逻辑长度、百分比或自动规则替换当前高度。 */
    pub fn with_height(mut self, height: impl Into<Length>) -> Self {
        (self.height, self.height_rule) = split_length(height.into());
        self
    }

    /** 在参与测量前统一校验尺寸、间距和弹性系数。 */
    fn normalized(self) -> Self {
        Self {
            margin: self.margin.normalized(),
            padding: self.padding.map(Insets::normalized),
            aspect_ratio: self.aspect_ratio.filter(|r| r.is_finite() && *r > 0.0),
            weight: self
                .weight
                .filter(|weight| weight.is_finite() && *weight > 0.),
            flex_grow: self.flex_grow.map(length),
            flex_shrink: self.flex_shrink.map(length),
            ..self
        }
    }

    /** 将当前宽度规则解析到实际可用宽度内。 */
    fn width(self, available: f32) -> f32 {
        let width = self
            .width_rule
            .and_then(|rule| rule.resolve(available))
            .or(self.width);
        dimension(width, self.min_width, self.max_width, available).min(self.width_limit(available))
    }

    /** 为测量保留显式最小宽度所需的空间。 */
    fn width_limit(self, available: f32) -> f32 {
        available.max(self.min_width.map(length).unwrap_or_default())
    }

    /** 应用固定高度以及最小、最大限制。 */
    fn height(self, natural: f32) -> f32 {
        dimension(self.height, self.min_height, self.max_height, natural)
    }
}

/** 分离固定尺寸和需要结合父级空间解析的规则。 */
fn split_length(size: Length) -> (Option<f32>, Option<Length>) {
    match size {
        Length::Px(px) => (Some(px), None),
        rule => (None, Some(rule)),
    }
}

/** 把无效或负的逻辑距离归零。 */
fn length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/** 按明确尺寸或自然尺寸求值，并限制在有效的最小和最大范围中。 */
fn dimension(size: Option<f32>, min: Option<f32>, max: Option<f32>, fallback: f32) -> f32 {
    let finite = |size: Option<f32>| {
        size.filter(|value| value.is_finite())
            .map(|value| value.max(0.0))
    };
    let minimum = finite(min).unwrap_or(0.0);
    let maximum = finite(max).unwrap_or(f32::MAX).max(minimum);
    finite(size).unwrap_or(fallback).clamp(minimum, maximum)
}

/** 每份对应的主轴长度。常规情况一次除法，带约束且有冲突时求单调分段函数的解。 */
fn share_unit(
    budget: f32,
    items: impl Iterator<Item = (f32, Option<f32>, Option<f32>)> + Clone,
) -> f32 {
    let total = items.clone().map(|(factor, _, _)| factor).sum::<f32>();
    if total <= 0. || !total.is_finite() || budget <= 0. {
        return 0.;
    }
    let unit = budget / total;
    let occupied = |unit: f32| {
        items
            .clone()
            .map(|(factor, min, max)| dimension(Some(unit * factor), min, max, 0.))
            .sum::<f32>()
    };
    if (occupied(unit) - budget).abs() < 0.0001 {
        return unit;
    }
    let mut lower = 0.;
    let least = items
        .clone()
        .filter_map(|(factor, _, _)| (factor > 0.).then_some(factor))
        .fold(total, f32::min);
    let mut upper = (budget / least).min(f32::MAX);
    for _ in 0..32 {
        let trial = lower + (upper - lower) * 0.5;
        if occupied(trial) < budget {
            lower = trial;
        } else {
            upper = trial;
        }
    }
    upper
}

/** 声明阶段的节点类型以及首次挂载要使用的控件或组合函数。 */
enum Content {
    /** 没有独立组合生命周期的底层控件。 */
    Control(/** 待挂载的底层控件。 */ Box<dyn Control>),
    /** 组织子项并可选带有自己的控件表面。 */
    Container(
        /** 同级子项的组织和定位方式。 */ Axis,
        /** 容器自身可选的交互表面。 */ Option<Box<MountedElement>>,
    ),
    /** 只重新执行所依赖信息发生变化的子树声明。 */
    Scope(/** 生成同级节点的声明函数。 */ Box<dyn Fn() -> Vec<Node>>),
    /** 具有挂载期状态和副作用的独立组件。 */
    Component(/** 允许反复执行声明的组件值。 */ Box<dyn Component>),
}

/** 容器组织同级子项的测量和摆放方式。 */
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    /** 从上到下按次序排列。 */
    Vertical,
    /** 沿纵向排列并将整组内容居中。 */
    CenteredVertical,
    /** 按行分配可用宽度，需要时换行。 */
    Horizontal,
    /** 区分基础内容和覆盖内容。 */
    Layered,
    /** 在同一内容区域内独立定位多项。 */
    Stack,
    /** 将遮罩与前景作为模态层组织。 */
    Modal,
}

/** 带 ID 的布局节点。ID 在同一父容器的直接子节点中唯一。 */
pub struct Node {
    /** 当前逻辑父级内用于复用实例的局部标识。 */
    id: String,
    /** 独立于尺寸的可见性、语义和输入选项。 */
    options: crate::NodeOptions,
    /** 覆盖默认朗读名称的动态文字。 */
    accessibility_label: Option<Binding<String>>,
    /** 当前节点参与测量和摆放的约束。 */
    layout: Layout,
    /** 可选的背景填充色与边线颜色绑定。 */
    backdrop: Option<Binding<(u32, u32)>>,
    /** 传给此声明及其后代的共享配置。 */
    provided: Vec<Rc<dyn Any>>,
    /** 等待首次挂载的控件、容器或声明。 */
    content: Content,
    /** 相邻子节点之间的逻辑间距。 */
    gap: f32,
    /** 调用方按声明顺序传入的子内容。 */
    children: Vec<Node>,
    /** 将此节点与单独呈现的弹出内容关联的配置。 */
    floating: Option<Floating>,
}

impl Node {
    /** 设置节点的输入、语义和可见性配置。 */
    pub fn with_options(mut self, options: crate::NodeOptions) -> Self {
        /* 没有处理器的阻挡层同样参与绘制顺序，避免下层按钮接收到点击。 */
        if (options.hit_test == HitTest::Block || options.gestures.is_some())
            && matches!(self.content, Content::Container(_, None))
        {
            self = self.with_container_surface(Element::new(crate::Rect::new(0.)));
        }
        self.options = options;
        self
    }

    /** 提供辅助功能查找与朗读使用的名称。 */
    pub fn with_accessibility_label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /** 让行、列和叠层拥有自己的交互表面，子节点仍由原容器排列。 */
    pub fn with_container_surface(mut self, surface: Element) -> Self {
        let Content::Container(_, face) = &mut self.content else {
            panic!("只有布局容器支持设置交互表面");
        };
        let (element, children, _) = unpack_element(surface);
        assert!(children.is_empty(), "交互表面的子节点应由布局容器提供");
        *face = Some(Box::new(element));
        self
    }

    /** 父容器据此判断是否需要额外边距，不依赖子控件的具体类型。 */
    pub fn edge_to_edge(&self) -> bool {
        self.options.edge_to_edge
            || self.group_inset().is_some()
            || matches!(&self.content, Content::Component(component) if component.edge_to_edge())
    }

    /** 返回相邻分组所需的缩进。未声明分组时为 None。 */
    pub fn group_inset(&self) -> Option<f32> {
        self.options.group_inset
    }

    /** 让自定义节点与相邻的分组项共享一条分隔线。 */
    pub fn grouped(mut self, inset: f32) -> Self {
        self.options.group_inset = Some(length(inset));
        self
    }

    /** 父组件组合子节点时读取其声明的布局约束。 */
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /** 组合布局可以识别直接放入插槽的组件，保留其余自定义内容的声明尺寸。 */
    pub fn is_component<C: Component>(&self) -> bool {
        self.component_ref::<C>().is_some()
    }

    /** 父容器可以在挂载前读取直接子组件的尺寸配置。 */
    pub fn component_ref<C: Component>(&self) -> Option<&C> {
        let Content::Component(component) = &self.content else {
            return None;
        };
        (component.as_ref() as &dyn Any).downcast_ref()
    }

    /** 为底层控件指定局部身份与布局，创建可挂载声明。 */
    pub fn control(id: impl Into<String>, layout: Layout, control: impl Control + 'static) -> Self {
        Self {
            id: id.into(),
            layout,
            backdrop: None,
            accessibility_label: None,
            options: Default::default(),
            provided: Vec::new(),
            content: Content::Control(Box::new(control)),
            gap: 0.0,
            children: Vec::new(),
            floating: None,
        }
    }

    /** 在控件内部垂直排列子节点。滚动容器保留子节点的输入，其余控件的子节点用于展示。 */
    pub fn control_with_children(
        id: impl Into<String>,
        layout: Layout,
        control: impl Control + 'static,
        gap: f32,
        children: Vec<Node>,
    ) -> Self {
        let id = id.into();
        validate_children(&id, &children);
        Self {
            children,
            gap: length(gap),
            ..Self::control(id, layout, control)
        }
    }

    /** 声明一个以当前 ID 挂载和协调的组件。 */
    pub fn component(id: impl Into<String>, layout: Layout, component: impl Component) -> Self {
        Self::component_with_children(id, layout, component, 0.0, Vec::new())
    }

    /** 将调用方提供的显示内容附到组件的根元素。 */
    pub fn component_with_children(
        id: impl Into<String>,
        layout: Layout,
        component: impl Component,
        gap: f32,
        children: Vec<Node>,
    ) -> Self {
        let id = id.into();
        validate_children(&id, &children);
        Self {
            id,
            layout,
            backdrop: None,
            accessibility_label: None,
            options: Default::default(),
            provided: Vec::new(),
            content: Content::Component(Box::new(component)),
            gap: length(gap),
            children,
            floating: None,
        }
    }

    /** 创建垂直容器。同一父容器下重复声明 ID 会触发 panic。 */
    pub fn column(id: impl Into<String>, layout: Layout, gap: f32, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Vertical, gap, children)
    }

    /** 将垂直排列的子节点作为一组置于容器高度的中央。 */
    pub fn centered_column(
        id: impl Into<String>,
        layout: Layout,
        gap: f32,
        children: Vec<Node>,
    ) -> Self {
        Self::container(id, layout, Axis::CenteredVertical, gap, children)
    }

    /** 创建水平容器。先分配显式宽度，未指定宽度的子节点均分剩余空间。 */
    pub fn row(id: impl Into<String>, layout: Layout, gap: f32, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Horizontal, gap, children)
    }

    /** 所有参与测量的子项按轴取最大占用。覆盖项仍然绘制和接收输入。 */
    pub fn stack(id: impl Into<String>, layout: Layout, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Stack, 0., children)
    }

    /** 在相同边界内叠放内容。第一层参与固有高度计算，上层独立使用显式尺寸。 */
    pub fn layers(id: impl Into<String>, layout: Layout, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Layered, 0.0, children)
    }

    /** 将最后一层作为模态层，仅其后代接收输入。 */
    pub fn modal_layers(id: impl Into<String>, layout: Layout, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Modal, 0.0, children)
    }

    /** 锚点使用普通布局，浮层脱离滚动裁剪并在根视口内摆放。 */
    pub fn floating(
        id: impl Into<String>,
        layout: Layout,
        mut floating: Floating,
        anchor: Option<Node>,
        popup: Option<Node>,
    ) -> Self {
        floating.has_anchor = anchor.is_some();
        floating.has_popup = popup.is_some();
        let mut node = Self::column(id, layout, 0.0, anchor.into_iter().chain(popup).collect());
        node.floating = Some(floating);
        node
    }

    /** 校验同级标识并按指定排列方式组装子声明。 */
    fn container(
        id: impl Into<String>,
        layout: Layout,
        axis: Axis,
        gap: f32,
        children: Vec<Node>,
    ) -> Self {
        let id = id.into();
        validate_children(&id, &children);
        Self {
            id,
            layout,
            backdrop: None,
            accessibility_label: None,
            options: Default::default(),
            provided: Vec::new(),
            content: Content::Container(axis, None),
            gap: length(gap),
            children,
            floating: None,
        }
    }

    /** 创建可响应信号读取的垂直容器，重新声明时按直接子节点 ID 保留实例。 */
    pub fn scope(
        id: impl Into<String>,
        layout: Layout,
        gap: f32,
        compose: impl Fn() -> Vec<Node> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            layout,
            backdrop: None,
            accessibility_label: None,
            options: Default::default(),
            provided: Vec::new(),
            content: Content::Scope(Box::new(compose)),
            gap: length(gap),
            children: Vec::new(),
            floating: None,
        }
    }

    /** 给布局容器添加背景及一逻辑像素边框。绑定值依次为填充色、边框色。 */
    pub fn with_backdrop(mut self, colors: impl Into<Binding<(u32, u32)>>) -> Self {
        if matches!(&self.content, Content::Container(..) | Content::Scope(_)) {
            self.backdrop = Some(colors.into());
        }
        self
    }

    /** 创建独立场景并首次挂载此声明树。 */
    pub fn mount(self) -> Scene {
        Scene::new(self, None)
    }

    /** 为已有根配置再提供一层默认服务。显式注入的同类服务优先。 */
    pub fn mount_with_service<T: 'static>(self, service: Rc<T>) -> Scene {
        Scene::new(self, Some(service))
    }

    /** 用于停靠区默认填充。调用方指定的尺寸优先。 */
    pub fn with_default_height(mut self, height: Length) -> Self {
        if self.layout.height.is_none() && self.layout.height_rule.is_none() {
            self.layout = self.layout.with_height(height);
        }
        self
    }

    /** 将共享配置传递给此节点及其后代组件。同类型配置以最近的节点为准。 */
    pub fn with_context<T: 'static>(mut self, value: Rc<T>) -> Self {
        self.provided.push(value);
        self
    }

    /** 将多层局部环境应用于现有节点，保留控件自身更近的配置。 */
    pub fn with_environment(mut self, values: &[Rc<dyn Any>]) -> Self {
        self.provided.splice(..0, values.iter().cloned());
        self
    }

    /** 按最近配置优先的顺序查找根节点服务。 */
    pub(crate) fn root_service<T: 'static>(&self) -> Option<Rc<T>> {
        self.provided
            .iter()
            .rev()
            .find_map(|value| value.clone().downcast::<T>().ok())
    }
}

/** 挂载后保留的控件编号或可持续更新的声明范围。 */
enum MountedContent {
    /** 没有独立组合生命周期的底层控件。 */
    Control(/** 窗口控件表中的有效编号。 */ usize),
    /** 组织子项并可选带有自己的控件表面。 */
    Container(
        /** 同级子项的组织和定位方式。 */ Axis,
        /** 可选容器表面在场景控件表中的编号。 */ Option<usize>,
    ),
    /** 只重新执行所依赖信息发生变化的子树声明。 */
    Scope(/** 可重新求值的局部声明记录。 */ Box<MountedScope>),
    /** 具有挂载期状态和副作用的独立组件。 */
    Component(/** 挂载期间保留的组件及其上下文状态。 */ Box<MountedComponent>),
}

impl MountedContent {
    /** 取得当前节点的控件编号，纯声明或无表面的容器可以没有编号。 */
    fn index(&self) -> Option<usize> {
        match self {
            Self::Control(index) => Some(*index),
            Self::Component(scope) => Some(scope.index),
            Self::Container(_, index) => *index,
            Self::Scope(_) => None,
        }
    }

    /** 判断本节点是否需要参与响应式声明刷新。 */
    fn observes_reads(&self) -> bool {
        match self {
            Self::Scope(_) => true,
            Self::Component(scope) => scope.needs_compose || scope.observer.is_some(),
            Self::Control(_) | Self::Container(..) => false,
        }
    }
}

/** 组件的当前声明、持久状态和按需重声明所需的依赖。 */
struct MountedComponent {
    /** 当前组件独有的局部状态与副作用登记表。 */
    composition: crate::component::composition::CompositionState,
    /** 本次声明所采用的组件值。 */
    component: Box<dyn Component>,
    /** 组件主动读取可用宽度后建立的测量信号。 */
    available_width: Option<Signal<f32>>,
    /** 跟踪上轮实际读取的声明依赖。 */
    observer: Option<FrameObserver>,
    /** 由组件按具体类型保留的挂载状态。 */
    state: Option<Box<dyn Any>>,
    /** 本轮配置是否要求重新生成元素。 */
    needs_compose: bool,
    /** 该组件生成的底层控件在场景中的编号。 */
    index: usize,
    /** 由组件内部生成的子项数，用来分开匹配调用方子项。 */
    declared_len: usize,
}

/** 只负责生成子树的独立声明范围。 */
struct MountedScope {
    /** 重新生成当前局部子树的函数。 */
    compose: Box<dyn Fn() -> Vec<Node>>,
    /** 上次执行时建立的依赖订阅。 */
    observer: Option<FrameObserver>,
    /** 当前声明是否需要再次执行。 */
    needs_compose: bool,
}

/** 场景中跨帧存在的逻辑节点，协调声明、几何和已挂载子树。 */
pub(crate) struct MountedNode {
    /** 仅检查构建分配挂载序号，卸载后相同声明路径的新节点获得新序号。 */
    #[cfg(feature = "inspector")]
    inspection: inspect::Tracking,
    /** 仅在本次挂载期间有效的焦点目标。 */
    focus_registration: Option<FocusRegistration>,
    /** 当前逻辑父级内用于复用实例的局部标识。 */
    id: String,
    /** 独立于尺寸的可见性、语义和输入选项。 */
    options: crate::NodeOptions,
    /** 覆盖默认朗读名称的动态文字。 */
    accessibility_label: Option<Binding<String>>,
    /** 当前节点参与测量和摆放的约束。 */
    layout: Layout,
    /** 可选的背景填充色与边线颜色绑定。 */
    backdrop: Option<Binding<(u32, u32)>>,
    /** 节点和后代可以读取的继承配置。 */
    context: ContextValues,
    /** 本轮摆放得到的实际区域。 */
    bounds: Bounds,
    /** 控件报告的标准外框信息。 */
    frame: Option<BorderFrame>,
    /** 合并相邻外框后仍要绘制的边。 */
    border_edges: BorderEdges,
    /** 该子树是否含有需要参与边线处理的外框。 */
    contains_frames: bool,
    /** 后代绘制与交互共享的有效裁剪范围。 */
    content_clip: Bounds,
    /** 已经过约束计算的节点高度。 */
    height: f32,
    /** 最近一次测量所依据的宽度。 */
    measured_width: f32,
    /** 子内容报告的可选自然宽度。 */
    preferred_width: Option<f32>,
    /** 当前行是否要把此项纳入自动分配。 */
    auto_flex: bool,
    /** 本项是否位于换行后的开头。 */
    line_start: bool,
    /** 是否需要在摆放时领取父级分配的剩余高度。 */
    fills_height: bool,
    /** 包含可滚动内容的自然高度。 */
    content_height: f32,
    /** 汇总已参与布局的子项及其间距得到的高度。 */
    children_height: f32,
    /** 当前子树的测量结果是否仍可安全复用。 */
    reuse_measurement: bool,
    /** 已经挂载的控件或声明记录。 */
    content: MountedContent,
    /** 相邻子节点之间的逻辑间距。 */
    gap: f32,
    /** 按当前可见次序保留的挂载子项。 */
    children: Vec<MountedNode>,
    /** 子树内是否存在需要检查的局部声明。 */
    contains_scopes: bool,
    /** 将此节点与单独呈现的弹出内容关联的配置。 */
    floating: Option<Floating>,
    /** 子树内是否有独立呈现的浮层。 */
    contains_floating_layers: bool,
    /** 子树内是否还有需要采样的属性过渡。 */
    contains_motion: bool,
}

/** 判断当前层是否需要独立摆放弹出内容。 */
fn has_popup(floating: Option<&Floating>) -> bool {
    floating.is_some_and(|spec| spec.has_popup)
}

/** 按控件编号保存的可见范围与输入路由信息。 */
#[derive(Clone, Copy, Default)]
pub(crate) struct Placement {
    /** 当前子树是否继承静音偏好。 */
    pub muted: bool,
    /** 对实际激活反馈音的可选覆盖。 */
    pub activation_sound: Option<crate::Sound>,
    /** 是否从键盘焦点遍历中跳过。 */
    pub skip_focus: bool,
    /** 本次摆放读到的焦点请求序号。 */
    pub focus_request: u64,
    /** 接收子树激活通知的最近祖先编号。 */
    pub observer: Option<usize>,
    /** 决定命中自身与后代的优先规则。 */
    pub hit_test: HitTest,
    /** 应用滚动与平移后的实际控件边界。 */
    pub bounds: Bounds,
    /** 本次绘制需要保留的边线。 */
    pub border_edges: BorderEdges,
    /** 控件允许参与处理的外框边线掩码。 */
    pub border_mask: BorderEdges,
    /** 裁剪后实际可见且允许命中的区域。 */
    pub visible: Bounds,
    /* 普通容器会裁剪焦点范围，滚动视口中的子节点可在获得焦点后滚入视野。 */
    /** 供键盘焦点遍历与滚动显示使用的边界。 */
    pub focus_bounds: Bounds,
    /** 控件实际采用的内容留白。 */
    pub padding: Option<Insets>,
    /** 最近的滚动祖先编号，供滚轮转交和焦点显示使用。 */
    pub scroll_ancestor: Option<usize>,
    /** 用于裁剪和显示目标子项的最近视口。 */
    pub scroll_viewport: Option<Bounds>,
    /** 由滚动祖先施加的内容位移。 */
    pub scroll_offset: f32,
    /** 祖先是否已经禁止当前子树接收交互。 */
    pub input_blocked: bool,
    /** 限制当前子树输入范围的模态层编号。 */
    pub modal: Option<usize>,
    /* 正文和每个浮层分别命中，触摸扩展不能越过浮层边界。 */
    /** 当前节点所属的独立命中层。 */
    pub layer: Option<usize>,
}

/** 普通内容和模态内容共用的分层顺序及锚点记录。 */
struct LayerQueue<T> {
    /** 按打开顺序等待处理的普通浮层。 */
    ordinary: VecDeque<(u64, T)>,
    /** 独立管理输入范围的模态层队列。 */
    modal: VecDeque<(u64, T)>,
    /** 按控制器标识和逻辑归属查找锚点及其可见范围。 */
    anchors: HashMap<(usize, Option<usize>), (Bounds, Bounds)>,
}

impl<T> LayerQueue<T> {
    /** 为本轮遍历创建空的浮层和锚点记录。 */
    fn new() -> Self {
        Self {
            ordinary: VecDeque::new(),
            modal: VecDeque::new(),
            anchors: HashMap::new(),
        }
    }

    /** 按层的类别和打开顺序登记待处理内容。 */
    fn push(&mut self, layer: T, modal: bool, order: u64) {
        let queue = if modal {
            &mut self.modal
        } else {
            &mut self.ordinary
        };
        let position = queue.partition_point(|(other, _)| *other <= order);
        queue.insert(position, (order, layer));
    }

    /** 依照层级规则取出下一个需要遍历的内容。 */
    fn next(&mut self) -> Option<T> {
        /* 父模态层展示后，先处理它的普通浮层，再处理下一层模态。 */
        self.ordinary
            .pop_front()
            .or_else(|| self.modal.pop_front())
            .map(|(_, layer)| layer)
    }
}

impl Placement {
    /** 静音优先。没有提交的拖动和被拒绝的操作不能因配置了提示音而发声。 */
    pub(crate) fn feedback(&self, sound: Option<crate::Sound>) -> Option<crate::Sound> {
        if self.muted {
            None
        } else {
            sound.map(|original| self.activation_sound.unwrap_or(original))
        }
    }
}
impl MountedNode {
    /** 从最近祖先的配置链中按类型取得共享值。 */
    pub(crate) fn inherited<T: 'static>(&self) -> Option<Rc<T>> {
        self.context.get()
    }

    /** 计算除独立浮层以外的直接子项数。 */
    fn main_children_count(&self) -> usize {
        self.children.len() - usize::from(has_popup(self.floating.as_ref()))
    }

    /** 分离普通内容和独立摆放的弹出节点。 */
    fn split_layers(&self) -> (&[Self], Option<&Self>) {
        let (main, layers) = self.children.split_at(self.main_children_count());
        (main, layers.first())
    }

    /** 合并有效内容留白、保留边线和背景轮廓占用。 */
    fn content_padding(&self) -> Insets {
        let padding = self.effective_padding().unwrap_or_default();
        if self.backdrop.is_some() {
            Insets {
                left: padding.left + BACKDROP_BORDER_WIDTH,
                top: padding.top + BACKDROP_BORDER_WIDTH,
                right: padding.right + BACKDROP_BORDER_WIDTH,
                bottom: padding.bottom + BACKDROP_BORDER_WIDTH,
            }
        } else {
            padding
        }
    }

    /** 判断节点是否独立于普通布局流。 */
    fn outside_flow(&self) -> bool {
        matches!(&self.content, MountedContent::Component(scope) if scope.component.outside_flow())
    }

    /** 时间线只在含过渡的分支取样。视口外的过渡保持时间语义，但不请求下一帧。 */
    pub(crate) fn sample_motion(
        &mut self,
        time: u64,
        settings: crate::InteractionSettings,
        viewport: Bounds,
        visible: bool,
        running: &mut bool,
        redraw: &mut bool,
    ) -> bool {
        if !self.contains_motion {
            return false;
        }
        let visible = visible && self.options.visibility() == crate::Visibility::Visible;
        let mut resized = false;
        if let Some(motion) = &mut self.options.motion {
            let (changed, active) = motion.sample(time, settings, &mut self.layout);
            resized = changed;
            *running |= active;
            let on_screen = if self.bounds.is_empty() {
                viewport.contains(self.bounds.x, self.bounds.y)
            } else {
                !self.bounds.intersect(viewport).is_empty()
            };
            *redraw |= active && visible && on_screen;
        }
        let show_children = visible && !self.collapsed();
        let viewport = if self.bounds.is_empty() {
            viewport
        } else {
            self.content_clip.intersect(viewport)
        };
        let primary = self.main_children_count();
        for (position, child) in self
            .children
            .iter_mut()
            .enumerate()
            .filter(|(_, child)| child.contains_motion)
        {
            let clip = if position < primary {
                viewport
            } else {
                self.context.viewport_bounds()
            };
            resized |= child.sample_motion(time, settings, clip, show_children, running, redraw);
        }
        self.reuse_measurement &= !resized;
        resized
    }

    /** 读取本轮采样后的展开比例。 */
    fn expansion(&self) -> Option<f32> {
        self.options
            .motion
            .as_ref()?
            .expansion
            .as_ref()
            .map(crate::AnimatedValue::value)
    }

    /** 判断当前节点是否应跳过占位和输入。 */
    fn collapsed(&self) -> bool {
        self.options.visibility() == crate::Visibility::Collapsed
            || self.outside_flow()
            || self
                .options
                .motion
                .as_ref()
                .is_some_and(|motion| motion.collapsed())
    }

    /** 返回未由独立视口接管的根内容最大滚动距离。 */
    pub(crate) fn max_scroll(&self) -> f32 {
        if self.content.index().is_some() || self.fills_height {
            0.0
        } else {
            (self.content_height - self.bounds.height).max(0.0)
        }
    }

    /** 扣除留白后得到键盘焦点应尽量滚入的区域。 */
    pub(crate) fn focus_viewport(&self) -> Bounds {
        self.content_padding().apply(self.bounds)
    }
}
