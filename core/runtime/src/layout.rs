//! 布局节点的测量、摆放、裁剪和按 ID 查询。

use std::any::Any;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::component::{ContextValues, SoundOutput};
use crate::element::MountedElement;
use crate::floating::FloatingEvents;
use crate::mounted_controls::MountedControls;
use crate::{
    Binding, Bounds, Command, Component, ComponentContext, Control, Element, Floating,
    FrameObserver, Scene, Signal,
};

const BACKDROP_BORDER_WIDTH: f32 = 1.0;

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
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub margin: Insets,
    pub padding: Option<Insets>,
}

impl Layout {
    fn normalized(self) -> Self {
        Self {
            margin: self.margin.normalized(),
            padding: self.padding.map(Insets::normalized),
            ..self
        }
    }

    fn width(self, available: f32) -> f32 {
        dimension(self.width, self.min_width, self.max_width, available).min(available)
    }

    fn preferred_width(self) -> Option<f32> {
        self.width
            .filter(|width| width.is_finite())
            .map(|width| dimension(Some(width), self.min_width, self.max_width, 0.0))
    }

    fn height(self, natural: f32) -> f32 {
        dimension(self.height, self.min_height, self.max_height, natural)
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
    layout: Layout,
    backdrop: Option<Binding<(u32, u32)>>,
    provided: Option<Rc<dyn Any>>,
    content: Content,
    gap: f32,
    children: Vec<Node>,
    floating: Option<Floating>,
}

impl Node {
    pub fn control(id: impl Into<String>, layout: Layout, control: impl Control + 'static) -> Self {
        Self {
            id: id.into(),
            layout,
            backdrop: None,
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
        Scene::new(self)
    }

    /// 将共享配置传递给此节点及其后代组件。同类型配置以最近的节点为准。
    pub fn with_context<T: 'static>(mut self, value: Rc<T>) -> Self {
        self.provided = Some(value);
        self
    }

    pub(crate) fn into_mounted(
        self,
        controls: &mut MountedControls,
        viewport: Signal<Bounds>,
        sound: Rc<SoundOutput>,
    ) -> MountedNode {
        self.mount_with_context(controls, &ContextValues::for_scene(viewport, sound))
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
                let mut effects = Vec::new();
                let element = FrameObserver::track_component(&mut observer, || {
                    component.render(&mut ComponentContext::new(
                        &mut state,
                        &context,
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
            layout: self.layout.normalized(),
            backdrop: self.backdrop,
            context,
            bounds: Bounds::default(),
            content_clip: Bounds::default(),
            height: 0.0,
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
    layout: Layout,
    backdrop: Option<Binding<(u32, u32)>>,
    context: ContextValues,
    bounds: Bounds,
    content_clip: Bounds,
    height: f32,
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
    pub visible: Bounds,
    // 普通容器会裁剪焦点范围，滚动视口中的子节点可在获得焦点后滚入视野。
    pub focus_bounds: Bounds,
    pub padding: Option<Insets>,
    pub scroll_ancestor: Option<usize>,
    pub scroll_viewport: Option<Bounds>,
    pub input_blocked: bool,
    pub modal: Option<usize>,
}

#[derive(Clone, Copy)]
struct Arrangement {
    clip: Bounds,
    focus_clip: Option<Bounds>,
    scroll_ancestor: Option<usize>,
    frame_scroll: f32,
    input_blocked: bool,
    modal: Option<usize>,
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
            let size = (popup.layout.width(viewport.width), popup.height);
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
                },
                placements,
                controls,
                layers,
            );
        }
        if !self.input_blocked
            && (is_modal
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
        let padding = self.layout.padding.unwrap_or_default();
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

    fn measure(&mut self, controls: &MountedControls, remeasure_all: bool) -> f32 {
        if self.reuse_measurement && !remeasure_all {
            return self.outer_height();
        }
        // 控件的自然高度保留基本尺寸，组合内容超出时再撑开控件。
        let count = self.main_children_count();
        let (main, layers) = self.children.split_at_mut(count);
        for child in layers {
            child.measure(controls, remeasure_all);
        }
        let child_heights = main
            .iter_mut()
            .map(|child| child.measure(controls, remeasure_all));
        self.children_height = match self.content {
            MountedContent::Container(Axis::Horizontal) => child_heights.fold(0.0, f32::max),
            MountedContent::Container(Axis::Layered | Axis::Modal) => {
                let mut first_height = None;
                // 覆盖层仍需要测量，但不会撑高下方的布局。
                for height in child_heights {
                    first_height.get_or_insert(height);
                }
                first_height.unwrap_or_default()
            }
            _ => child_heights.sum::<f32>() + self.gap * count.saturating_sub(1) as f32,
        };
        let padding = self.content_padding();
        let padded_children = self.children_height + padding.top + padding.bottom;
        let (extra, reads_signals) = if let Some(index) = self.content.index() {
            let control = controls.get(index);
            let ((natural, scrolls_children, extra), reads_signals) =
                FrameObserver::track_measurement(|| {
                    (
                        length(control.height()),
                        !self.children.is_empty() && control.scrolls_children(),
                        length(control.extra_height()),
                    )
                });
            self.content_height = if self.children.is_empty() || scrolls_children {
                natural + padding.top + padding.bottom
            } else {
                natural.max(padded_children)
            };
            (extra, reads_signals)
        } else {
            self.content_height = padded_children;
            (0.0, false)
        };
        self.height = self.layout.height(self.content_height) + extra;
        // 有信号依赖的分支重测时重新订阅，旧 Control 也可能依赖内部可变状态。
        self.reuse_measurement = !reads_signals
            && !matches!(self.content, MountedContent::Control(_))
            && self.children.iter().all(|child| child.reuse_measurement);
        self.outer_height()
    }

    fn outer_height(&self) -> f32 {
        self.height + self.layout.margin.top + self.layout.margin.bottom
    }

    pub(crate) fn measure_frame(
        &mut self,
        viewport: Bounds,
        controls: &MountedControls,
        remeasure_all: bool,
    ) {
        self.measure(controls, remeasure_all);
        let frame = self.layout.margin.apply(viewport);
        let height = if self.content.index().is_some() {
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
        if self.content.index().is_some() {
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
        if let Some(index) = self.content.index() {
            let mut placement = Placement {
                bounds,
                visible,
                focus_bounds: focus_clip.map_or(bounds, |clip| bounds.intersect(clip)),
                padding: self.layout.padding,
                scroll_ancestor,
                scroll_viewport: None,
                input_blocked: area.input_blocked,
                modal: area.modal,
            };
            if let Some((viewport, offset)) = controls.get(index).scroll_content(
                bounds,
                self.layout.padding,
                self.children_height,
            ) {
                inner = viewport.intersect(bounds);
                y = inner.y - offset;
                // 键盘能滚动到视口之外的子节点，仍保留普通容器的内容裁剪。
                let available = focus_clip.map_or(inner, |clip| clip.intersect(inner));
                placement.scroll_viewport = Some(available);
                focus_clip = available.is_empty().then(Bounds::default);
                scroll_ancestor = Some(index);
            } else if matches!(&self.content, MountedContent::Component(_))
                && !controls.get(index).focusable()
            {
                // 无激活语义的元素允许子组件在内容区独立交互。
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
            input_blocked: area.input_blocked,
            modal: area.modal,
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
        if matches!(
            self.content,
            MountedContent::Container(Axis::CenteredVertical)
        ) {
            y += (inner.height - self.children_height).max(0.0) * 0.5;
        }
        let layered = matches!(
            self.content,
            MountedContent::Container(Axis::Layered | Axis::Modal)
        );
        let modal = matches!(self.content, MountedContent::Container(Axis::Modal));
        let count = self.main_children_count();
        let (main, popup) = self.children.split_at_mut(count);
        if let Some(spec) = &self.floating {
            let anchor = main.first().map_or(bounds, |child| {
                let available = child.layout.margin.apply(Bounds { y, ..inner });
                Bounds {
                    width: child.layout.width(available.width),
                    height: child.height,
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
            let bounds = Bounds {
                width: child.layout.width(available.width),
                height: child.height,
                ..available
            };
            children.focus_clip = child.focus_clip(bounds, focus_clip);
            children.input_blocked = area.input_blocked || (modal && index + 1 < count);
            child.arrange(bounds, children, placements, controls, layers);
            if !layered {
                y += margin.top + bounds.height + margin.bottom + self.gap;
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
        let mut available = inner.width - self.gap * self.children.len().saturating_sub(1) as f32;
        let mut flexible_count = 0;
        for child in &self.children {
            let layout = child.layout;
            available -= layout.margin.left + layout.margin.right;
            if let Some(width) = layout.preferred_width() {
                available -= width;
            } else {
                flexible_count += 1;
            }
        }
        let flexible_width = available.max(0.0) / flexible_count.max(1) as f32;
        let end = inner.x + inner.width;
        let mut x = inner.x;
        let focus_clip = area.focus_clip;
        for child in &mut self.children {
            let margin = child.layout.margin;
            x += margin.left;
            let remaining = (end - x - margin.right).max(0.0);
            let preferred = child
                .layout
                .preferred_width()
                .unwrap_or_else(|| child.layout.width(flexible_width));
            let bounds = Bounds {
                x,
                y: inner.y + margin.top,
                width: preferred.min(remaining),
                height: child.height,
            };
            area.focus_clip = child.focus_clip(bounds, focus_clip);
            child.arrange(bounds, area, placements, controls, layers);
            x += bounds.width + margin.right + self.gap;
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

    pub(crate) fn paint_frame(
        &self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(usize, Bounds, Option<Insets>, &mut Vec<Command>) -> f32,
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

    fn paint<'a>(
        &'a self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(usize, Bounds, Option<Insets>, &mut Vec<Command>) -> f32,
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
        let offset = if let Some(index) = self.content.index() {
            paint_control(index, self.bounds, self.layout.padding, out)
        } else {
            if let Some(backdrop) = &self.backdrop {
                let (fill, border) = backdrop.get();
                paint_backdrop(self.bounds, fill, border, out);
            }
            0.0
        };
        if children.is_empty() {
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
