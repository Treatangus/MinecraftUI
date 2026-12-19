//! 布局节点的测量、摆放、裁剪和按 ID 查询。

mod borders;

use std::any::Any;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::component::{ContextValues, SceneResources};
use crate::element::MountedElement;
use crate::floating::FloatingEvents;
use crate::mounted_controls::MountedControls;
use crate::{
    Binding, BorderCollapse, BorderEdges, BorderFrame, Bounds, Command, Component,
    ComponentContext, Control, CrossAxisAlignment, Element, Floating, FrameObserver, Length,
    MainAxisAlignment, Scene, Signal,
};

const BACKDROP_BORDER_WIDTH: f32 = 1.0;

/// 同一次控件绘制提供子内容位移和子内容绘制完毕后使用的滚动前景。
type PaintedControl<'a> = (f32, Option<&'a dyn crate::ScrollInput>);

/// 按左、上、右、下四边表示逻辑像素间距。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Insets {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left: length(left),
            top: length(top),
            right: length(right),
            bottom: length(bottom),
        }
    }

    fn normalized(self) -> Self {
        Self::new(self.left, self.top, self.right, self.bottom)
    }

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
    fn from(value: f32) -> Self {
        Self::new(value, value, value, value)
    }
}

/// 布局使用逻辑像素。未指定宽度时占用父容器分配的可用宽度。
#[derive(Clone, Copy, Debug, Default)]
pub struct Layout {
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// 非固定尺寸在父级完成测量后解析。固定尺寸仍由 width 和 height 持有。
    pub width_rule: Option<Length>,
    pub height_rule: Option<Length>,
    pub justify: MainAxisAlignment,
    pub align: CrossAxisAlignment,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub aspect_ratio: Option<f32>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub wrap: bool,
    pub margin: Insets,
    pub padding: Option<Insets>,
    pub border_edges: BorderEdges,
    pub border_collapse: BorderCollapse,
}

impl Layout {
    pub fn has_bounded_height(self) -> bool {
        self.height.is_some() || self.height_rule.is_some_and(|rule| rule != Length::Auto)
    }

    pub fn with_width(mut self, width: impl Into<Length>) -> Self {
        (self.width, self.width_rule) = split_length(width.into());
        self
    }

    pub fn with_height(mut self, height: impl Into<Length>) -> Self {
        (self.height, self.height_rule) = split_length(height.into());
        self
    }

    fn normalized(self) -> Self {
        Self {
            margin: self.margin.normalized(),
            padding: self.padding.map(Insets::normalized),
            aspect_ratio: self.aspect_ratio.filter(|r| r.is_finite() && *r > 0.0),
            flex_grow: self.flex_grow.map(length),
            flex_shrink: self.flex_shrink.map(length),
            ..self
        }
    }

    fn width(self, available: f32) -> f32 {
        let width = self
            .width_rule
            .and_then(|rule| rule.resolve(available))
            .or(self.width);
        dimension(width, self.min_width, self.max_width, available).min(available)
    }

    fn height(self, natural: f32) -> f32 {
        dimension(self.height, self.min_height, self.max_height, natural)
    }
}

fn split_length(size: Length) -> (Option<f32>, Option<Length>) {
    match size {
        Length::Px(px) => (Some(px), None),
        rule => (None, Some(rule)),
    }
}

fn length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn dimension(size: Option<f32>, min: Option<f32>, max: Option<f32>, fallback: f32) -> f32 {
    let finite = |size: Option<f32>| size.filter(|value| value.is_finite()).map(length);
    let minimum = finite(min).unwrap_or(0.0);
    let maximum = finite(max).unwrap_or(f32::MAX).max(minimum);
    finite(size).unwrap_or(fallback).clamp(minimum, maximum)
}

enum Content {
    Control(Box<dyn Control>),
    Container(Axis),
    Scope(Box<dyn Fn() -> Vec<Node>>),
    Component(Box<dyn Component>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Vertical,
    CenteredVertical,
    Horizontal,
    Layered,
    Modal,
}

/// 带 ID 的布局节点。ID 在同一父容器的直接子节点中唯一。
pub struct Node {
    id: String,
    accessibility_label: Option<Binding<String>>,
    layout: Layout,
    backdrop: Option<Binding<(u32, u32)>>,
    provided: Option<Rc<dyn Any>>,
    content: Content,
    gap: f32,
    children: Vec<Node>,
    floating: Option<Floating>,
}

impl Node {
    pub fn with_accessibility_label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// 父组件组合子节点时读取其声明的布局约束。
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// 组合布局可以识别直接放入插槽的组件，保留其余自定义内容的声明尺寸。
    pub fn is_component<C: Component>(&self) -> bool {
        self.component_ref::<C>().is_some()
    }

    /// 父容器可以在挂载前读取直接子组件的尺寸配置。
    pub fn component_ref<C: Component>(&self) -> Option<&C> {
        let Content::Component(component) = &self.content else {
            return None;
        };
        (component.as_ref() as &dyn Any).downcast_ref()
    }

    pub fn control(id: impl Into<String>, layout: Layout, control: impl Control + 'static) -> Self {
        Self {
            id: id.into(),
            layout,
            backdrop: None,
            accessibility_label: None,
            provided: None,
            content: Content::Control(Box::new(control)),
            gap: 0.0,
            children: Vec::new(),
            floating: None,
        }
    }

    /// 在控件内部垂直排列子节点。滚动容器保留子节点的输入，其余控件的子节点用于展示。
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

    /// 声明一个以当前 ID 挂载和协调的组件。
    pub fn component(id: impl Into<String>, layout: Layout, component: impl Component) -> Self {
        Self::component_with_children(id, layout, component, 0.0, Vec::new())
    }

    /// 将调用方提供的显示内容附到组件的根元素。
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
            provided: None,
            content: Content::Component(Box::new(component)),
            gap: length(gap),
            children,
            floating: None,
        }
    }

    /// 创建垂直容器。同一父容器下重复声明 ID 会触发 panic。
    pub fn column(id: impl Into<String>, layout: Layout, gap: f32, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Vertical, gap, children)
    }

    /// 将垂直排列的子节点作为一组置于容器高度的中央。
    pub fn centered_column(
        id: impl Into<String>,
        layout: Layout,
        gap: f32,
        children: Vec<Node>,
    ) -> Self {
        Self::container(id, layout, Axis::CenteredVertical, gap, children)
    }

    /// 创建水平容器。先分配显式宽度，未指定宽度的子节点均分剩余空间。
    pub fn row(id: impl Into<String>, layout: Layout, gap: f32, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Horizontal, gap, children)
    }

    /// 在相同边界内叠放内容。第一层参与固有高度计算，上层独立使用显式尺寸。
    pub fn layers(id: impl Into<String>, layout: Layout, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Layered, 0.0, children)
    }

    /// 将最后一层作为模态层，仅其后代接收输入。
    pub fn modal_layers(id: impl Into<String>, layout: Layout, children: Vec<Node>) -> Self {
        Self::container(id, layout, Axis::Modal, 0.0, children)
    }

    /// 锚点使用普通布局，浮层脱离滚动裁剪并在根视口内摆放。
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
            provided: None,
            content: Content::Container(axis),
            gap: length(gap),
            children,
            floating: None,
        }
    }

    /// 创建可响应信号读取的垂直容器，重新声明时按直接子节点 ID 保留实例。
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
            provided: None,
            content: Content::Scope(Box::new(compose)),
            gap: length(gap),
            children: Vec::new(),
            floating: None,
        }
    }

    /// 给布局容器添加背景及一逻辑像素边框。绑定值依次为填充色、边框色。
    pub fn with_backdrop(mut self, colors: impl Into<Binding<(u32, u32)>>) -> Self {
        if matches!(&self.content, Content::Container(_) | Content::Scope(_)) {
            self.backdrop = Some(colors.into());
        }
        self
    }

    pub fn mount(self) -> Scene {
        Scene::new(self, None)
    }

    /// 为已有根配置再提供一层默认服务。显式注入的同类服务优先。
    pub fn mount_with_service<T: 'static>(self, service: Rc<T>) -> Scene {
        Scene::new(self, Some(service))
    }

    /// 用于停靠区默认填充。调用方指定的尺寸优先。
    pub fn with_default_height(mut self, height: Length) -> Self {
        if self.layout.height.is_none() && self.layout.height_rule.is_none() {
            self.layout = self.layout.with_height(height);
        }
        self
    }

    /// 将共享配置传递给此节点及其后代组件。同类型配置以最近的节点为准。
    pub fn with_context<T: 'static>(mut self, value: Rc<T>) -> Self {
        self.provided = Some(value);
        self
    }

    pub(crate) fn into_mounted(
        self,
        controls: &mut MountedControls,
        resources: Rc<SceneResources>,
        service: Option<Rc<dyn Any>>,
    ) -> MountedNode {
        self.mount_with_context(
            controls,
            &ContextValues::for_scene(resources).extend(service),
        )
    }

    fn mount_with_context(
        self,
        controls: &mut MountedControls,
        inherited: &ContextValues,
    ) -> MountedNode {
        let context = inherited.extend(self.provided);
        // 布局顺序可以改变，控件仍通过稳定槽位访问。
        let mut gap = self.gap;
        let mut children = self.children;
        let content = match self.content {
            Content::Control(control) => MountedContent::Control(controls.insert(control)),
            Content::Container(axis) => MountedContent::Container(axis),
            Content::Scope(compose) => MountedContent::Scope(Box::new(MountedScope {
                compose,
                observer: None,
                needs_compose: true,
            })),
            Content::Component(component) => {
                let mut observer = None;
                let mut state = None;
                let mut available_width = None;
                let mut effects = Vec::new();
                let element = FrameObserver::track_component(&mut observer, || {
                    component.render(&mut ComponentContext::new(
                        &mut state,
                        &context,
                        self.layout,
                        &mut available_width,
                        &mut effects,
                    ))
                });
                let (primitive, mut declared, declared_gap) = unpack_element(element);
                let declared_len = declared.len();
                gap = if children.is_empty() {
                    declared_gap
                } else {
                    gap
                };
                declared.append(&mut children);
                validate_children(&self.id, &declared);
                children = declared;
                let index = controls.insert(Box::new(primitive));
                controls.stage_effects(index, effects);
                MountedContent::Component(Box::new(MountedComponent {
                    component,
                    observer,
                    state,
                    available_width,
                    needs_compose: false,
                    index,
                    declared_len,
                }))
            }
        };
        let children: Vec<_> = children
            .into_iter()
            .map(|node| node.mount_with_context(controls, &context))
            .collect();
        let contains_scopes =
            content.observes_reads() || children.iter().any(|n| n.contains_scopes);
        let contains_floating_layers = has_popup(self.floating.as_ref())
            || children.iter().any(|n| n.contains_floating_layers);
        MountedNode {
            id: self.id,
            accessibility_label: self.accessibility_label,
            layout: self.layout.normalized(),
            backdrop: self.backdrop,
            context,
            bounds: Bounds::default(),
            frame: None,
            border_edges: BorderEdges::ALL,
            contains_frames: false,
            content_clip: Bounds::default(),
            height: 0.0,
            measured_width: 0.0,
            preferred_width: None,
            auto_flex: false,
            line_start: false,
            fills_height: false,
            content_height: 0.0,
            children_height: 0.0,
            reuse_measurement: false,
            content,
            gap,
            children,
            contains_scopes,
            floating: self.floating,
            contains_floating_layers,
        }
    }
}

fn unpack_element(element: Element) -> (MountedElement, Vec<Node>, f32) {
    let Element {
        accessibility_label,
        accessibility_checked,
        primitive,
        activation,
        animation,
        tracks_pointer,
        range_input,
        scroll_input,
        text_input,
        escape,
        children,
        gap,
    } = element;
    (
        MountedElement {
            accessibility_label,
            accessibility_checked,
            primitive,
            activation,
            animation,
            tracks_pointer,
            range_input,
            scroll_input,
            text_input,
            escape,
            pointer_sound: None,
        },
        children,
        length(gap),
    )
}

fn validate_children(id: &str, children: &[Node]) {
    let mut siblings = HashSet::with_capacity(children.len());
    for child in children {
        assert!(
            siblings.insert(child.id.as_str()),
            "duplicate child ID {:?} in node {id:?}",
            child.id
        );
    }
}

enum MountedContent {
    Control(usize),
    Container(Axis),
    Scope(Box<MountedScope>),
    Component(Box<MountedComponent>),
}

impl MountedContent {
    fn index(&self) -> Option<usize> {
        match self {
            Self::Control(index) => Some(*index),
            Self::Component(scope) => Some(scope.index),
            Self::Container(_) | Self::Scope(_) => None,
        }
    }

    fn observes_reads(&self) -> bool {
        match self {
            Self::Scope(_) => true,
            Self::Component(scope) => scope.needs_compose || scope.observer.is_some(),
            Self::Control(_) | Self::Container(_) => false,
        }
    }
}

struct MountedComponent {
    component: Box<dyn Component>,
    available_width: Option<Signal<f32>>,
    observer: Option<FrameObserver>,
    state: Option<Box<dyn Any>>,
    needs_compose: bool,
    index: usize,
    declared_len: usize,
}

struct MountedScope {
    compose: Box<dyn Fn() -> Vec<Node>>,
    observer: Option<FrameObserver>,
    needs_compose: bool,
}

pub(crate) struct MountedNode {
    id: String,
    accessibility_label: Option<Binding<String>>,
    layout: Layout,
    backdrop: Option<Binding<(u32, u32)>>,
    context: ContextValues,
    bounds: Bounds,
    frame: Option<BorderFrame>,
    border_edges: BorderEdges,
    contains_frames: bool,
    content_clip: Bounds,
    height: f32,
    measured_width: f32,
    preferred_width: Option<f32>,
    auto_flex: bool,
    line_start: bool,
    fills_height: bool,
    content_height: f32,
    children_height: f32,
    reuse_measurement: bool,
    content: MountedContent,
    gap: f32,
    children: Vec<MountedNode>,
    contains_scopes: bool,
    floating: Option<Floating>,
    contains_floating_layers: bool,
}

fn has_popup(floating: Option<&Floating>) -> bool {
    floating.is_some_and(|spec| spec.has_popup)
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Placement {
    pub bounds: Bounds,
    pub border_edges: BorderEdges,
    pub border_mask: BorderEdges,
    pub visible: Bounds,
    // 普通容器会裁剪焦点范围，滚动视口中的子节点可在获得焦点后滚入视野。
    pub focus_bounds: Bounds,
    pub padding: Option<Insets>,
    pub scroll_ancestor: Option<usize>,
    pub scroll_viewport: Option<Bounds>,
    pub scroll_offset: f32,
    pub input_blocked: bool,
    pub modal: Option<usize>,
    // 正文和每个浮层分别命中，触摸扩展不能越过浮层边界。
    pub layer: Option<usize>,
}

#[derive(Clone, Copy)]
struct Arrangement {
    clip: Bounds,
    focus_clip: Option<Bounds>,
    scroll_ancestor: Option<usize>,
    frame_scroll: f32,
    input_blocked: bool,
    modal: Option<usize>,
    layer: Option<usize>,
}

struct PendingLayer<'a> {
    popup: Option<&'a mut MountedNode>,
    spec: &'a Floating,
    anchor: Bounds,
    anchor_visible: Bounds,
    input_blocked: bool,
    modal: Option<usize>,
}

struct LayerQueue<T> {
    ordinary: VecDeque<T>,
    modal: VecDeque<T>,
}

impl<T> LayerQueue<T> {
    fn new() -> Self {
        Self {
            ordinary: VecDeque::new(),
            modal: VecDeque::new(),
        }
    }

    fn push(&mut self, layer: T, modal: bool) {
        let queue = if modal {
            &mut self.modal
        } else {
            &mut self.ordinary
        };
        queue.push_back(layer);
    }

    fn next(&mut self) -> Option<T> {
        // 父模态层展示后，先处理它的普通浮层，再处理下一层模态。
        self.ordinary.pop_front().or_else(|| self.modal.pop_front())
    }
}

impl<'a> PendingLayer<'a> {
    fn arrange(
        self,
        viewport: Bounds,
        placements: &mut [Placement],
        controls: &MountedControls,
        events: &mut Vec<FloatingEvents>,
        layers: &mut LayerQueue<PendingLayer<'a>>,
    ) {
        let mut surface = Bounds::default();
        let mut modal = self.modal;
        let mut is_modal = false;
        if let Some(popup) = self.popup {
            let size = (popup.measured_width, popup.height);
            if !self.input_blocked
                && (self.spec.scrim.is_some()
                    || !self.spec.has_anchor
                    || !self.anchor_visible.is_empty())
            {
                surface = self.spec.surface(viewport, self.anchor, size);
            }
            if self.spec.scrim.is_some() && !surface.is_empty() {
                modal = Some(events.len());
                is_modal = true;
            }
            popup.arrange(
                surface,
                Arrangement {
                    clip: viewport,
                    focus_clip: Some(surface),
                    scroll_ancestor: None,
                    frame_scroll: 0.0,
                    input_blocked: self.input_blocked || surface.is_empty(),
                    modal,
                    layer: Some(events.len()),
                },
                placements,
                controls,
                layers,
            );
        }
        if !self.input_blocked
            && (!surface.is_empty()
                || self.spec.retains_focus
                || self.spec.presence.is_some()
                || self.spec.key.is_some()
                || self.spec.outside.is_some())
        {
            events.push(FloatingEvents {
                spec: self.spec.clone(),
                anchor: self.anchor_visible,
                surface,
                modal,
                is_modal,
            });
        }
    }
}

impl MountedNode {
    pub(crate) fn refresh_scopes(
        &mut self,
        controls: &mut MountedControls,
        waker: Option<&Rc<dyn Fn()>>,
    ) -> bool {
        if !self.contains_scopes {
            return false;
        }
        let mut changed = false;
        if let MountedContent::Scope(scope) = &mut self.content {
            let observer = scope.observer.get_or_insert_with(|| {
                let observer = FrameObserver::default();
                observer.set_waker(waker.cloned());
                observer
            });
            if scope.needs_compose || observer.is_dirty() {
                let children = observer.track_isolated(&scope.compose);
                validate_children(&self.id, &children);
                scope.needs_compose = false;
                self.reconcile_children(children, controls);
                changed = true;
            }
        }
        if let MountedContent::Component(scope) = &mut self.content {
            if scope.needs_compose || scope.observer.as_ref().is_some_and(FrameObserver::is_dirty) {
                let mut effects = Vec::new();
                let element = FrameObserver::track_component(&mut scope.observer, || {
                    scope.component.render(&mut ComponentContext::new(
                        &mut scope.state,
                        &self.context,
                        self.layout,
                        &mut scope.available_width,
                        &mut effects,
                    ))
                });
                let (mut primitive, children, gap) = unpack_element(element);
                let remaining = self.children.split_off(scope.declared_len);
                validate_component_children(&self.id, &children, &remaining);
                scope.needs_compose = false;
                scope.declared_len = children.len();
                if remaining.is_empty() {
                    self.gap = gap;
                }
                controls.try_update(scope.index, &mut primitive);
                self.children = reconcile_group(
                    std::mem::take(&mut self.children),
                    children,
                    controls,
                    &self.context,
                );
                self.children.extend(remaining);
                controls.stage_effects(scope.index, effects);
                changed = true;
            }
            if let Some(observer) = &scope.observer {
                observer.set_waker(waker.cloned());
            }
        }
        for child in &mut self.children {
            changed |= child.refresh_scopes(controls, waker);
        }
        self.reuse_measurement &= !changed;
        // 静态组件在声明完成后退出更新扫描，父作用域重新声明时再加入。
        self.contains_scopes = self.content.observes_reads()
            || self.children.iter().any(|child| child.contains_scopes);
        self.update_layer_flag();
        changed
    }

    pub(crate) fn set_scope_waker(&self, waker: Option<&Rc<dyn Fn()>>) {
        if !self.contains_scopes {
            return;
        }
        match &self.content {
            MountedContent::Scope(scope) => {
                if let Some(observer) = &scope.observer {
                    observer.set_waker(waker.cloned());
                }
            }
            MountedContent::Component(scope) => {
                if let Some(observer) = &scope.observer {
                    observer.set_waker(waker.cloned());
                }
            }
            _ => {}
        }
        for child in &self.children {
            child.set_scope_waker(waker);
        }
    }

    pub(crate) fn visit_controls(&self, visit: &mut impl FnMut(usize)) {
        let mut layers = LayerQueue::new();
        self.visit_main_controls(visit, &mut layers);
        while let Some(layer) = layers.next() {
            layer.visit_main_controls(visit, &mut layers);
        }
    }

    fn visit_main_controls<'a>(
        &'a self,
        visit: &mut impl FnMut(usize),
        layers: &mut LayerQueue<&'a Self>,
    ) {
        if let Some(index) = self.content.index() {
            visit(index);
        }
        let (main, layer) = self.split_layers();
        if let (Some(layer), Some(spec)) = (layer, &self.floating) {
            layers.push(layer, spec.scrim.is_some());
        }
        for child in main {
            child.visit_main_controls(visit, layers);
        }
    }

    fn main_children_count(&self) -> usize {
        self.children.len() - usize::from(has_popup(self.floating.as_ref()))
    }

    fn split_layers(&self) -> (&[Self], Option<&Self>) {
        let (main, layers) = self.children.split_at(self.main_children_count());
        (main, layers.first())
    }

    fn reconcile_children(&mut self, next: Vec<Node>, controls: &mut MountedControls) {
        // 只有重新声明的兄弟组才需要按 ID 匹配，对应实例保留原来的槽位。
        self.children = reconcile_group(
            std::mem::take(&mut self.children),
            next,
            controls,
            &self.context,
        );
        self.contains_scopes = self.content.observes_reads()
            || self.children.iter().any(|child| child.contains_scopes);
        self.update_layer_flag();
    }

    fn update_layer_flag(&mut self) {
        self.contains_floating_layers = has_popup(self.floating.as_ref())
            || self
                .children
                .iter()
                .any(|child| child.contains_floating_layers);
    }

    fn reconcile(
        mut self,
        mut next: Node,
        controls: &mut MountedControls,
        inherited: &ContextValues,
    ) -> Self {
        let retain = match (&self.content, &mut next.content) {
            (MountedContent::Control(index), Content::Control(control)) => {
                controls.try_update(*index, control.as_mut())
            }
            (MountedContent::Container(_), Content::Container(_))
            | (MountedContent::Scope(_), Content::Scope(_)) => true,
            (MountedContent::Component(scope), Content::Component(component)) => {
                scope.component.as_ref().type_id() == component.as_ref().type_id()
            }
            _ => false,
        };
        if !retain {
            self.remove(controls);
            return next.mount_with_context(controls, inherited);
        }

        self.reuse_measurement = false;
        self.layout = next.layout.normalized();
        self.backdrop = next.backdrop;
        self.accessibility_label = next.accessibility_label;
        self.floating = next.floating;
        self.context = inherited.extend(next.provided);
        self.gap = next.gap;
        match (&mut self.content, next.content) {
            (MountedContent::Container(axis), Content::Container(next)) => *axis = next,
            (MountedContent::Scope(scope), Content::Scope(compose)) => {
                // 重新声明的作用域闭包可能捕获了不同的属性。
                scope.compose = compose;
                scope.needs_compose = true;
                return self;
            }
            (MountedContent::Component(scope), Content::Component(component)) => {
                scope.component = component;
                scope.needs_compose = true;
                self.contains_scopes = true;
                let supplied = self.children.split_off(scope.declared_len);
                self.children.extend(reconcile_group(
                    supplied,
                    next.children,
                    controls,
                    &self.context,
                ));
                return self;
            }
            _ => {}
        }
        self.reconcile_children(next.children, controls);
        self
    }

    fn remove(self, controls: &mut MountedControls) {
        for child in self.children {
            child.remove(controls);
        }
        if let Some(index) = self.content.index() {
            controls.remove(index);
        }
    }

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

    /// 只在请求自然宽度时测量文字。普通行仍按等宽列分配，避免额外的字形度量。
    fn natural_width(&self, controls: &MountedControls) -> Option<f32> {
        let padding = self.content_padding();
        let mut width = self
            .content
            .index()
            .and_then(|index| controls.get(index).intrinsic_width());
        // 显式 Auto 优先采用组件自己的度量，避免长名称撑开紧凑图标栏。
        if self.layout.width_rule == Some(Length::Auto)
            && let Some(preferred) = width
        {
            return Some(preferred + padding.left + padding.right);
        }
        let horizontal = matches!(self.content, MountedContent::Container(Axis::Horizontal));
        let mut children = 0.0_f32;
        for (i, child) in self.children[..self.main_children_count()]
            .iter()
            .enumerate()
        {
            let preferred = child
                .layout
                .width
                .or_else(|| child.natural_width(controls))?;
            let outer = preferred + child.layout.margin.left + child.layout.margin.right;
            if horizontal {
                children += outer + if i > 0 { self.gap } else { 0.0 };
            } else {
                children = children.max(outer);
            }
            width = Some(width.unwrap_or_default().max(children));
        }
        width.map(|value| value + padding.left + padding.right)
    }

    fn measure(&mut self, controls: &MountedControls, remeasure_all: bool, width: f32) -> f32 {
        if self.reuse_measurement && !remeasure_all && self.measured_width == width {
            return self.outer_height();
        }
        self.measured_width = width;
        let padding = self.content_padding();
        let reserved = self.content.index().map_or(0.0, |index| {
            controls
                .get(index)
                .reserved_width(width, self.effective_padding())
        });
        let inner_width = (width - padding.left - padding.right - reserved).max(0.0);
        if let MountedContent::Component(component) = &self.content
            && let Some(signal) = &component.available_width
            && signal.set(inner_width)
        {
            self.context.width_changed();
        }
        let horizontal = matches!(self.content, MountedContent::Container(Axis::Horizontal));
        let hug_contents = if horizontal {
            self.layout.justify != MainAxisAlignment::Start
        } else {
            matches!(
                self.layout.align,
                CrossAxisAlignment::Center | CrossAxisAlignment::End
            )
        };
        // 控件的自然高度保留基本尺寸，组合内容超出时再撑开控件。
        let count = self.main_children_count();
        let has_children = !self.children.is_empty();
        let (main, layers) = self.children.split_at_mut(count);
        if let (Some(spec), Some(popup)) = (&self.floating, layers.first_mut()) {
            // 百分比相对根视口解析，再按浮层可用宽度测量，确保标题行与最终面框同宽。
            let viewport = self.context.viewport_bounds();
            let available = spec.available_bounds(viewport);
            let width = popup.layout.width(viewport.width).min(available.width);
            popup.measure(controls, remeasure_all, width);
        }
        let row_width = if horizontal {
            let margins: f32 = main.iter().map(|child| child.horizontal_margin()).sum();
            (inner_width - margins - self.gap * count.saturating_sub(1) as f32).max(0.0)
        } else {
            inner_width
        };
        let mut reads_width = false;
        for child in main.iter_mut() {
            let layout = child.layout;
            let margins = layout.margin.left + layout.margin.right;
            let limit = (inner_width - margins).max(0.0);
            let auto = layout.width_rule == Some(Length::Auto)
                || (layout.width_rule.is_none() && layout.width.is_none() && hug_contents);
            child.preferred_width = if auto {
                let (natural, observed) =
                    FrameObserver::track_measurement(|| child.natural_width(controls));
                reads_width |= observed;
                natural
                    .map(|w| dimension(Some(w), layout.min_width, layout.max_width, 0.0).min(limit))
            } else if layout.width.is_some()
                || matches!(layout.width_rule, Some(Length::Percent(_)))
            {
                let basis = if horizontal && matches!(layout.width_rule, Some(Length::Percent(_))) {
                    row_width
                } else {
                    limit
                };
                Some(layout.width(basis))
            } else {
                None
            };
            // 记录初始意图，避免分配过程中把已经测量过的 Auto 项误当作弹性项。
            child.auto_flex = child.preferred_width.is_none();
        }
        self.children_height = if horizontal {
            Self::measure_rows(
                main,
                inner_width,
                self.gap,
                self.layout.wrap,
                controls,
                remeasure_all,
            )
        } else {
            let layered = matches!(
                self.content,
                MountedContent::Container(Axis::Layered | Axis::Modal)
            );
            let mut height = 0.0;
            for (index, child) in main.iter_mut().enumerate() {
                let limit = (inner_width - child.horizontal_margin()).max(0.0);
                let assigned = child
                    .preferred_width
                    .unwrap_or_else(|| child.layout.width(limit));
                let actual = child.measure(controls, remeasure_all, assigned.min(limit));
                if index == 0 {
                    height = actual;
                } else if !layered {
                    height += self.gap + actual;
                }
            }
            height
        };
        let padded_children = self.children_height + padding.top + padding.bottom;
        let mut scrolling = false;
        let (extra, reads_signals) = if let Some(index) = self.content.index() {
            let control = controls.get(index);
            let ((natural, scrolls_children, extra), reads_signals) =
                FrameObserver::track_measurement(|| {
                    (
                        length(control.height_for_width(inner_width)),
                        control.scrolls_children(),
                        length(control.extra_height()),
                    )
                });
            scrolling = scrolls_children;
            self.content_height =
                if scrolls_children && self.layout.height_rule == Some(Length::Auto) {
                    // 先按完整内容测量，随后由布局上限截取视口，保留真实滚动范围。
                    padded_children
                } else if !has_children || scrolls_children {
                    natural + padding.top + padding.bottom
                } else {
                    natural.max(padded_children)
                };
            (extra, reads_signals)
        } else {
            self.content_height = padded_children;
            (0.0, false)
        };
        let natural = self
            .layout
            .aspect_ratio
            .map_or(self.content_height, |ratio| width / ratio);
        self.height = self.layout.height(natural) + extra;
        // 透明包装节点传递剩余高度请求。滚动内容沿滚动轴按自然高度测量。
        self.fills_height = self.layout.height_rule == Some(Length::Fill)
            || (self.layout.height.is_none()
                && self.layout.height_rule.is_none()
                && self.layout.aspect_ratio.is_none()
                && !scrolling
                && main.iter().any(|child| child.fills_height));
        // 有信号依赖的分支重测时重新订阅，旧 Control 也可能依赖内部可变状态。
        self.reuse_measurement = !reads_signals
            && !reads_width
            && !matches!(self.content, MountedContent::Control(_))
            && self.children.iter().all(|child| child.reuse_measurement);
        self.outer_height()
    }

    fn outer_height(&self) -> f32 {
        self.height + self.layout.margin.top + self.layout.margin.bottom
    }

    fn horizontal_margin(&self) -> f32 {
        self.layout.margin.left + self.layout.margin.right
    }

    fn row_basis(&self) -> f32 {
        self.preferred_width
            .unwrap_or_else(|| dimension(None, self.layout.min_width, self.layout.max_width, 0.0))
    }

    /// 先确定每行的边界，再分配剩余宽度。摆放阶段复用实际测量宽度。
    fn measure_rows(
        mut nodes: &mut [Self],
        width: f32,
        gap: f32,
        wrap: bool,
        controls: &MountedControls,
        remeasure_all: bool,
    ) -> f32 {
        let mut total = 0.0;
        while !nodes.is_empty() {
            let mut occupied = 0.0;
            let mut count = 0;
            for child in nodes.iter() {
                let outer = child.row_basis() + child.horizontal_margin();
                let next = occupied + outer + if count > 0 { gap } else { 0.0 };
                if wrap && count > 0 && next > width + 0.001 {
                    break;
                }
                occupied = next;
                count += 1;
            }
            let (line, rest) = nodes.split_at_mut(count);
            Self::distribute_width(line, width - occupied);
            let mut height = 0.0_f32;
            for (index, child) in line.iter_mut().enumerate() {
                child.line_start = index == 0;
                let assigned = child
                    .row_basis()
                    .min((width - child.horizontal_margin()).max(0.0));
                height = height.max(child.measure(controls, remeasure_all, assigned));
            }
            total += height;
            if !rest.is_empty() {
                total += gap;
            }
            nodes = rest;
        }
        total
    }

    fn flex_weight(&self, growing: bool) -> f32 {
        if growing {
            if self
                .layout
                .max_width
                .is_some_and(|limit| self.row_basis() >= limit)
            {
                return 0.0;
            }
            self.layout
                .flex_grow
                .unwrap_or(if self.auto_flex { 1.0 } else { 0.0 })
        } else {
            if self.row_basis() <= self.layout.min_width.map(length).unwrap_or_default() {
                return 0.0;
            }
            self.layout.flex_shrink.unwrap_or(1.0) * self.row_basis()
        }
    }

    fn distribute_width(line: &mut [Self], mut free: f32) {
        let growing = free > 0.0;
        // 已触及上下限的节点退出本轮分配，余量继续交给其他节点。
        for _ in 0..line.len() {
            if free.abs() < 0.001 {
                break;
            }
            let weights: f32 = line.iter().map(|child| child.flex_weight(growing)).sum();
            if weights <= 0.0 || !weights.is_finite() {
                break;
            }
            let share = free / weights;
            let mut used = 0.0;
            for child in line.iter_mut() {
                let weight = child.flex_weight(growing);
                if weight > 0.0 {
                    let base = child.row_basis();
                    let assigned = dimension(
                        Some(base + share * weight),
                        child.layout.min_width,
                        child.layout.max_width,
                        0.0,
                    );
                    child.preferred_width = Some(assigned);
                    used += assigned - base;
                }
            }
            if used.abs() < 0.001 {
                break;
            }
            free -= used;
        }
        // 最小宽度之和仍然放不下时，按比例保留各项的可见区域。
        if free < -0.001 {
            let sum: f32 = line.iter().map(Self::row_basis).sum();
            if sum > 0.0 {
                let ratio = ((sum + free) / sum).max(0.0);
                for child in line {
                    child.preferred_width = Some(child.row_basis() * ratio);
                }
            }
        }
    }

    fn resolved_height(&self, available: f32, fill: f32, bounded: bool) -> f32 {
        if !bounded {
            return self.height;
        }
        if self.fills_height {
            return self.layout.height(fill).min(available);
        }
        self.layout
            .height_rule
            .and_then(|rule| rule.resolve(available))
            .map_or(self.height, |height| self.layout.height(height))
    }

    pub(crate) fn measure_frame(
        &mut self,
        viewport: Bounds,
        controls: &MountedControls,
        remeasure_all: bool,
    ) {
        self.prepare_borders(controls, remeasure_all);
        let frame = self.layout.margin.apply(viewport);
        self.measure(controls, remeasure_all, self.layout.width(frame.width));
        let height = if let Some(h) = self
            .layout
            .height_rule
            .and_then(|rule| rule.resolve(frame.height))
        {
            self.layout.height(h)
        } else if self.content.index().is_some() && !self.fills_height {
            self.height
        } else {
            self.layout.height(frame.height)
        };
        self.bounds = Bounds {
            width: self.layout.width(frame.width),
            height: height.min(frame.height),
            ..frame
        };
    }

    pub(crate) fn max_scroll(&self) -> f32 {
        if self.content.index().is_some() || self.fills_height {
            0.0
        } else {
            (self.content_height - self.bounds.height).max(0.0)
        }
    }

    pub(crate) fn focus_viewport(&self) -> Bounds {
        self.content_padding().apply(self.bounds)
    }

    pub(crate) fn arrange_frame(
        &mut self,
        viewport: Bounds,
        scroll: f32,
        placements: &mut [Placement],
        controls: &MountedControls,
        events: &mut Vec<FloatingEvents>,
    ) {
        let mut layers = LayerQueue::new();
        self.arrange(
            self.bounds,
            Arrangement {
                clip: self.bounds,
                focus_clip: None,
                scroll_ancestor: None,
                frame_scroll: scroll,
                input_blocked: false,
                modal: None,
                layer: None,
            },
            placements,
            controls,
            &mut layers,
        );
        events.clear();
        while let Some(layer) = layers.next() {
            layer.arrange(viewport, placements, controls, events, &mut layers);
        }
    }

    fn arrange<'a>(
        &'a mut self,
        bounds: Bounds,
        area: Arrangement,
        placements: &mut [Placement],
        controls: &MountedControls,
        layers: &mut LayerQueue<PendingLayer<'a>>,
    ) {
        self.bounds = bounds;
        let visible = bounds.intersect(area.clip);
        let mut inner = self.content_padding().apply(bounds);
        let mut y = inner.y - area.frame_scroll;
        let mut focus_clip = area.focus_clip;
        let mut scroll_ancestor = area.scroll_ancestor;
        let mut bounded = true;
        let mut block_children = area.input_blocked;
        if let Some(index) = self.content.index() {
            let mut placement = Placement {
                bounds,
                border_edges: self.border_edges,
                border_mask: self.frame.map_or(BorderEdges::ALL, |frame| {
                    frame.edges & self.layout.border_edges
                }),
                visible,
                focus_bounds: focus_clip.map_or(bounds, |clip| bounds.intersect(clip)),
                padding: self.effective_padding(),
                scroll_ancestor,
                scroll_viewport: None,
                scroll_offset: 0.0,
                input_blocked: area.input_blocked,
                modal: area.modal,
                layer: area.layer,
            };
            if let Some((viewport, offset)) =
                controls
                    .get(index)
                    .scroll_content(bounds, placement.padding, self.children_height)
            {
                inner = viewport.intersect(bounds);
                y = inner.y - offset;
                bounded = false;
                // 键盘能滚动到视口之外的子节点，仍保留普通容器的内容裁剪。
                let available = focus_clip.map_or(inner, |clip| clip.intersect(inner));
                placement.scroll_viewport = Some(available);
                placement.scroll_offset = offset;
                focus_clip = available.is_empty().then(Bounds::default);
                scroll_ancestor = Some(index);
            } else if matches!(&self.content, MountedContent::Component(_))
                && (!controls.get(index).focusable() || controls.get(index).allows_child_input())
            {
                // 组合行让插槽先命中，整行禁用时也阻止子控件接收事件。
                block_children |=
                    controls.get(index).allows_child_input() && controls.get(index).disabled();
                focus_clip = Some(focus_clip.map_or(inner, |clip| inner.intersect(clip)));
            } else {
                // 按钮之类的子内容仅用于绘制，输入始终交给外层控件。
                y = inner.y + (inner.height - self.children_height).max(0.0) * 0.5;
                focus_clip = Some(Bounds::default());
            }
            placements[index] = placement;
        }
        self.content_clip = inner.intersect(visible);
        let mut children = Arrangement {
            clip: self.content_clip,
            focus_clip,
            scroll_ancestor,
            frame_scroll: 0.0,
            input_blocked: block_children,
            modal: area.modal,
            layer: area.layer,
        };
        if matches!(self.content, MountedContent::Container(Axis::Horizontal)) {
            self.arrange_row(
                Bounds { y, ..inner },
                children,
                placements,
                controls,
                layers,
            );
            return;
        }
        let layered = matches!(
            self.content,
            MountedContent::Container(Axis::Layered | Axis::Modal)
        );
        let modal = matches!(self.content, MountedContent::Container(Axis::Modal));
        let count = self.main_children_count();
        let (main, popup) = self.children.split_at_mut(count);
        let mut fill = 0.0;
        let mut gap = self.gap;
        if bounded && !layered {
            let mut remaining = inner.height - self.gap * count.saturating_sub(1) as f32;
            let mut flexible = 0;
            for child in main.iter() {
                let margin = child.layout.margin.top + child.layout.margin.bottom;
                remaining -= margin;
                if child.fills_height {
                    flexible += 1;
                } else {
                    remaining -= child.resolved_height((inner.height - margin).max(0.0), 0.0, true);
                }
            }
            if flexible > 0 {
                fill = remaining.max(0.0) / flexible as f32;
            } else {
                let justify = if matches!(
                    self.content,
                    MountedContent::Container(Axis::CenteredVertical)
                ) {
                    MainAxisAlignment::Center
                } else {
                    self.layout.justify
                };
                let (start, spacing) = justify.spacing(remaining, count);
                y += start;
                gap += spacing;
            }
        }
        if let Some(spec) = &self.floating {
            let anchor = main.first().map_or(bounds, |child| {
                let available = child.layout.margin.apply(Bounds { y, ..inner });
                Bounds {
                    width: child
                        .preferred_width
                        .unwrap_or_else(|| child.layout.width(available.width))
                        .min(available.width),
                    height: child.resolved_height(available.height, fill, bounded),
                    ..available
                }
            });
            layers.push(
                PendingLayer {
                    popup: popup.first_mut(),
                    spec,
                    anchor,
                    anchor_visible: anchor.intersect(self.content_clip),
                    input_blocked: area.input_blocked,
                    modal: area.modal,
                },
                spec.scrim.is_some() && spec.has_popup,
            );
        }
        for (index, child) in main.iter_mut().enumerate() {
            let margin = child.layout.margin;
            // 外边距计入容器布局，控件的命中区域从边距以内开始。
            let available = margin.apply(Bounds { y, ..inner });
            let width = child
                .preferred_width
                .unwrap_or_else(|| child.layout.width(available.width))
                .min(available.width);
            let bounds = Bounds {
                x: available.x + self.layout.align.offset(available.width - width),
                width,
                height: child.resolved_height(
                    available.height,
                    if layered { available.height } else { fill },
                    bounded,
                ),
                ..available
            };
            children.focus_clip = child.focus_clip(bounds, focus_clip);
            children.input_blocked = block_children || (modal && index + 1 < count);
            child.arrange(bounds, children, placements, controls, layers);
            if !layered {
                y += margin.top + bounds.height + margin.bottom + gap;
            }
        }
    }

    fn arrange_row<'a>(
        &'a mut self,
        inner: Bounds,
        mut area: Arrangement,
        placements: &mut [Placement],
        controls: &MountedControls,
        layers: &mut LayerQueue<PendingLayer<'a>>,
    ) {
        let focus_clip = area.focus_clip;
        let mut y = inner.y;
        let mut remaining = self.children.as_mut_slice();
        while !remaining.is_empty() {
            let count = remaining
                .iter()
                .skip(1)
                .position(|node| node.line_start)
                .map_or(remaining.len(), |index| index + 1);
            let (line, rest) = remaining.split_at_mut(count);
            let occupied = line
                .iter()
                .map(|node| node.measured_width + node.horizontal_margin())
                .sum::<f32>()
                + self.gap * (count - 1) as f32;
            let (start, spacing) = self.layout.justify.spacing(inner.width - occupied, count);
            let line_height = if self.layout.wrap {
                line.iter().map(Self::outer_height).fold(0.0, f32::max)
            } else {
                inner.height
            };
            let mut x = inner.x + start;
            for child in line {
                let margin = child.layout.margin;
                x += margin.left;
                let available = (line_height - margin.top - margin.bottom).max(0.0);
                let height = if self.layout.align == CrossAxisAlignment::Stretch
                    && child.layout.height_rule.is_none()
                    && child.layout.height.is_none()
                    && child.layout.aspect_ratio.is_none()
                {
                    child.layout.height(available)
                } else {
                    child.resolved_height(available, available, true)
                };
                let bounds = Bounds {
                    x,
                    y: y + margin.top + self.layout.align.offset(available - height),
                    width: child.measured_width,
                    height,
                };
                area.focus_clip = child.focus_clip(bounds, focus_clip);
                child.arrange(bounds, area, placements, controls, layers);
                x += bounds.width + margin.right + self.gap + spacing;
            }
            y += line_height + self.gap;
            remaining = rest;
        }
    }

    fn focus_clip(&self, bounds: Bounds, parent: Option<Bounds>) -> Option<Bounds> {
        if self.content.index().is_some() {
            parent
        } else {
            let inner = self.content_padding().apply(bounds);
            Some(parent.map_or(inner, |clip| inner.intersect(clip)))
        }
    }

    pub(crate) fn control_at_path(&self, path: &[String]) -> Option<usize> {
        let (id, rest) = path.split_first()?;
        if id != &self.id {
            return None;
        }
        if rest.is_empty() {
            return self.content.index();
        }
        self.children
            .iter()
            .find_map(|child| child.control_at_path(rest))
    }

    pub(crate) fn visit_semantics(
        &self,
        path: &mut Vec<String>,
        visit: &mut impl FnMut(&[String], Option<usize>, Bounds, Option<&Binding<String>>),
    ) {
        path.push(self.id.clone());
        if self.accessibility_label.is_some() || self.content.index().is_some() {
            visit(
                path,
                self.content.index(),
                self.bounds,
                self.accessibility_label.as_ref(),
            );
        }
        for child in &self.children {
            child.visit_semantics(path, visit);
        }
        path.pop();
    }

    pub(crate) fn lookup(&self, path: &[&str]) -> Option<Bounds> {
        if self.id.is_empty() && path.first().is_some_and(|id| !id.is_empty()) {
            return self.lookup_children(path);
        }
        let (id, descendants) = path.split_first()?;
        if *id != self.id {
            return None;
        }
        if descendants.is_empty() {
            return Some(self.bounds);
        }
        self.lookup_children(descendants)
    }

    fn lookup_children(&self, path: &[&str]) -> Option<Bounds> {
        self.children.iter().find_map(|child| child.lookup(path))
    }

    pub(crate) fn paint_frame<'scene>(
        &self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(
            usize,
            Bounds,
            Option<Insets>,
            &mut Vec<Command>,
        ) -> PaintedControl<'scene>,
    ) {
        let mut layers = LayerQueue::new();
        self.paint(clip, out, paint_control, &mut layers);
        while let Some((layer, scrim)) = layers.next() {
            if let Some(color) = scrim
                && color >> 24 != 0
                && !layer.bounds.is_empty()
            {
                out.push(Command::Rect {
                    x: clip.x,
                    y: clip.y,
                    width: clip.width,
                    height: clip.height,
                    color,
                });
            }
            layer.paint(clip, out, paint_control, &mut layers);
        }
    }

    fn paint<'a, 'scene>(
        &'a self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(
            usize,
            Bounds,
            Option<Insets>,
            &mut Vec<Command>,
        ) -> PaintedControl<'scene>,
        layers: &mut LayerQueue<(&'a Self, Option<u32>)>,
    ) {
        let (children, layer) = self.split_layers();
        if let (Some(layer), Some(spec)) = (layer, &self.floating) {
            layers.push((layer, spec.scrim), spec.scrim.is_some());
        }
        let visible = self.bounds.intersect(clip);
        if visible.is_empty() {
            for child in children
                .iter()
                .filter(|child| child.contains_floating_layers)
            {
                child.paint(Bounds::default(), out, paint_control, layers);
            }
            return;
        }
        let (offset, scroll) = if let Some(index) = self.content.index() {
            paint_control(index, self.bounds, self.effective_padding(), out)
        } else {
            if let Some(backdrop) = &self.backdrop {
                let (fill, border) = backdrop.get();
                paint_backdrop(self.bounds, fill, border, out);
            }
            (0.0, None)
        };
        if children.is_empty() {
            if let Some(scroll) = scroll {
                scroll.paint_overlay(out);
            }
            return;
        }
        let content_clip = self.content_clip;
        if content_clip.is_empty() {
            for child in children
                .iter()
                .filter(|child| child.contains_floating_layers)
            {
                child.paint(Bounds::default(), out, paint_control, layers);
            }
            return;
        }
        let clip_changed = content_clip != clip;
        // 只在容器缩小裁剪区域时压栈，减少重复裁剪命令。
        if clip_changed {
            out.push(Command::PushClip(content_clip));
        }
        if offset != 0.0 {
            out.push(Command::PushTranslation { x: 0.0, y: offset });
        }
        for child in children {
            child.paint(content_clip, out, paint_control, layers);
        }
        if offset != 0.0 {
            out.push(Command::PopTransform);
        }
        if clip_changed {
            out.push(Command::PopClip);
        }
        if let Some(scroll) = scroll {
            scroll.paint_overlay(out);
        }
    }
}

fn validate_component_children(id: &str, declared: &[Node], supplied: &[MountedNode]) {
    validate_children(id, declared);
    // 调用方内容和组件内部内容共享父级，禁止两个来源声明相同的 ID。
    for child in declared {
        assert!(
            !supplied.iter().any(|existing| existing.id == child.id),
            "duplicate child ID {:?} in node {id:?}",
            child.id
        );
    }
}

fn reconcile_group(
    previous: Vec<MountedNode>,
    next: Vec<Node>,
    controls: &mut MountedControls,
    inherited: &ContextValues,
) -> Vec<MountedNode> {
    if previous
        .iter()
        .map(|child| child.id.as_str())
        .eq(next.iter().map(|child| child.id.as_str()))
    {
        return previous
            .into_iter()
            .zip(next)
            .map(|(child, node)| child.reconcile(node, controls, inherited))
            .collect();
    }
    // 索引仅用于匹配位置，消失的节点按原顺序清理。
    let mut index_by_id: HashMap<_, _> = previous
        .iter()
        .enumerate()
        .map(|(index, child)| (child.id.clone(), index))
        .collect();
    let mut previous: Vec<_> = previous.into_iter().map(Some).collect();
    let matched = next
        .into_iter()
        .map(|node| {
            if let Some(index) = index_by_id.remove(&node.id) {
                previous[index]
                    .take()
                    .unwrap()
                    .reconcile(node, controls, inherited)
            } else {
                node.mount_with_context(controls, inherited)
            }
        })
        .collect();
    for child in previous.into_iter().flatten() {
        child.remove(controls);
    }
    matched
}

fn paint_backdrop(bounds: Bounds, fill: u32, border: u32, out: &mut Vec<Command>) {
    let right = bounds.x + bounds.width;
    let bottom = bounds.y + bounds.height;
    let horizontal = BACKDROP_BORDER_WIDTH.min(bounds.width * 0.5);
    let vertical = BACKDROP_BORDER_WIDTH.min(bounds.height * 0.5);
    // 九宫格的背景与边框在同一像素边界拼合，避免四条边重复覆盖。
    out.push(Command::RectMatrix {
        x: [bounds.x, bounds.x + horizontal, right - horizontal, right],
        y: [bounds.y, bounds.y + vertical, bottom - vertical, bottom],
        colors: [
            [border, border, border],
            [border, fill, border],
            [border, border, border],
        ],
    });
}
