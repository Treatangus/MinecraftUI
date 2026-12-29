/*! 为声明分配挂载状态，按同级身份复用更新或移除子节点。 */

use super::{
    Content, Layout, MountedComponent, MountedContent, MountedNode, MountedScope, Node, has_popup,
    length,
};
use crate::component::element::MountedElement;
use crate::component::mounted_controls::MountedControls;
use crate::component::{ContextValues, SceneResources};
use crate::input::focus::FocusRegistration;
use crate::{BorderEdges, Bounds, ComponentContext, Element, FrameObserver, LayoutDirection};
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

impl Node {
    /** 以窗口资源和可选的宿主服务为起点挂载节点树。 */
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

    /** 继承上层环境并登记当前控件、组件与子项的挂载状态。 */
    fn mount_with_context(
        mut self,
        controls: &mut MountedControls,
        inherited: &ContextValues,
    ) -> MountedNode {
        let context = self
            .provided
            .into_iter()
            .fold(inherited.clone(), |context, value| {
                context.extend(Some(value))
            });
        let context = apply_direction(context, &mut self.options, &mut self.layout);
        let context = if self.options.muted {
            context.extend(Some(Rc::new(crate::component::Muted)))
        } else {
            context
        };
        /* 布局顺序可以改变，控件仍通过稳定槽位访问。 */
        let mut gap = self.gap;
        let mut children = self.children;
        let content = match self.content {
            Content::Control(control) => MountedContent::Control(controls.insert(control)),
            Content::Container(axis, face) => {
                MountedContent::Container(axis, face.map(|surface| controls.insert(surface)))
            }
            Content::Scope(compose) => MountedContent::Scope(Box::new(MountedScope {
                compose,
                observer: None,
                needs_compose: true,
            })),
            Content::Component(component) => {
                let mut observer = None;
                let mut state = None;
                let mut composition = crate::component::composition::CompositionState::default();
                let mut available_width = None;
                let mut effects = Vec::new();
                controls.declared();
                let element = FrameObserver::track_component(&mut observer, || {
                    composition.render(
                        component.as_ref(),
                        &mut ComponentContext::new(
                            &mut state,
                            &context,
                            self.layout,
                            &mut available_width,
                            &mut effects,
                        ),
                    )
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
                    composition,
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
        if let Some(layer) = self.floating.as_mut() {
            layer.mounted(None);
        }
        let contains_floating_layers = has_popup(self.floating.as_ref())
            || children.iter().any(|n| n.contains_floating_layers);
        MountedNode {
            contains_motion: self.options.motion.is_some()
                || children.iter().any(|child| child.contains_motion),
            focus_registration: FocusRegistration::attach(
                self.options.focus_requester.as_ref(),
                self.options.initial_focus,
            ),
            #[cfg(feature = "inspector")]
            inspection: super::inspect::Tracking::new(),
            id: self.id,
            options: self.options,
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

/** 分离元素的交互图元与子声明，保留声明时的间距。 */
pub(super) fn unpack_element(element: Element) -> (MountedElement, Vec<Node>, f32) {
    (element.control, element.children, length(element.gap))
}

/** 检查同一父节点下的身份唯一性，避免复用时串用状态。 */
pub(super) fn validate_children(id: &str, children: &[Node]) {
    let mut siblings = HashSet::with_capacity(children.len());
    for child in children {
        assert!(
            siblings.insert(child.id.as_str()),
            "duplicate child ID {:?} in node {id:?}",
            child.id
        );
    }
}

/** 最接近声明点的方向决定逻辑边，物理边不受方向切换影响。 */
fn apply_direction(
    context: ContextValues,
    options: &mut crate::NodeOptions,
    layout: &mut Layout,
) -> ContextValues {
    let context = if let Some(direction) = options.layout_direction {
        context.extend(Some(Rc::new(direction)))
    } else {
        context
    };
    if context.get::<LayoutDirection>().as_deref() == Some(&LayoutDirection::Rtl) {
        options.layout_direction = Some(LayoutDirection::Rtl);
        if let Some(value) = options.rtl_margin {
            layout.margin = value;
        }
        if let Some(value) = options.rtl_padding {
            layout.padding = Some(value);
        }
    }
    context
}

impl MountedNode {
    /** 仅刷新失效的声明，协调子树身份、输入和尺寸依赖。 */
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
                #[cfg(feature = "inspector")]
                self.inspection.declared(scope.needs_compose);
                controls.declared();
                let children = observer.track_isolated(&scope.compose);
                validate_children(&self.id, &children);
                scope.needs_compose = false;
                self.reconcile_children(children, controls);
                changed = true;
            }
        }
        if let MountedContent::Component(scope) = &mut self.content {
            if scope.needs_compose || scope.observer.as_ref().is_some_and(FrameObserver::is_dirty) {
                #[cfg(feature = "inspector")]
                self.inspection.declared(scope.needs_compose);
                let mut effects = Vec::new();
                controls.declared();
                let element = FrameObserver::track_component(&mut scope.observer, || {
                    scope.composition.render(
                        scope.component.as_ref(),
                        &mut ComponentContext::new(
                            &mut scope.state,
                            &self.context,
                            self.layout,
                            &mut scope.available_width,
                            &mut effects,
                        ),
                    )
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
        /* 静态组件在声明完成后退出更新扫描，父作用域重新声明时再加入。 */
        self.contains_scopes = self.content.observes_reads()
            || self.children.iter().any(|child| child.contains_scopes);
        self.update_layer_flag();
        changed
    }

    /** 将变化通知递交给所属场景，卸载时解除关联。 */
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

    /** 在当前上下文中按同级身份协调子声明。 */
    fn reconcile_children(&mut self, next: Vec<Node>, controls: &mut MountedControls) {
        /* 只有重新声明的兄弟组才需要按 ID 匹配，对应实例保留原来的槽位。 */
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

    /** 根据当前节点和后代刷新可跳过的子树标记。 */
    fn update_layer_flag(&mut self) {
        self.contains_motion = self.options.motion.is_some()
            || self.children.iter().any(|child| child.contains_motion);
        self.contains_floating_layers = has_popup(self.floating.as_ref())
            || self
                .children
                .iter()
                .any(|child| child.contains_floating_layers);
    }

    /** 尝试复用同身份实例，并将不兼容的旧节点交给场景卸载。 */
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
            (MountedContent::Container(..), Content::Container(..))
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

        let previous_layout = self.layout;
        let previous_context = self.context.clone();
        let previous_gap = self.gap;
        let reusable = self.reuse_measurement
            && self.options.motion.is_none()
            && next.options.motion.is_none()
            && next.options.visibility.is_none()
            && next.options.measured_size.is_none()
            && self.floating.is_none()
            && next.floating.is_none();
        self.reuse_measurement = false;
        self.layout = next.layout.normalized();
        self.backdrop = next.backdrop;
        self.accessibility_label = next.accessibility_label;
        if let (Some(current), Some(previous)) = (&mut next.options.motion, &self.options.motion) {
            current.preserve(previous);
        }
        self.options = next.options;
        self.contains_motion = self.options.motion.is_some()
            || self.children.iter().any(|child| child.contains_motion);
        if let Some(layer) = next.floating.as_mut() {
            layer.mounted(self.floating.as_ref());
        }
        self.floating = next.floating;
        self.context = next
            .provided
            .into_iter()
            .fold(inherited.clone(), |context, value| {
                context.extend(Some(value))
            });
        self.context = apply_direction(self.context, &mut self.options, &mut self.layout);
        self.layout = self.layout.normalized();
        FocusRegistration::update(
            &mut self.focus_registration,
            self.options.focus_requester.as_ref(),
        );
        if self.options.muted {
            self.context = self.context.extend(Some(Rc::new(crate::component::Muted)));
        }
        self.gap = next.gap;
        match (&mut self.content, next.content) {
            (MountedContent::Container(axis, index), Content::Container(next, surface)) => {
                *axis = next;
                /* 交互开关和换行都不改变布局节点及其子树的身份。 */
                match (*index, surface) {
                    (Some(current), Some(mut surface)) => {
                        controls.try_update(current, surface.as_mut());
                    }
                    (None, Some(surface)) => *index = Some(controls.insert(surface)),
                    (Some(current), None) => {
                        controls.remove(current);
                        *index = None;
                    }
                    (None, None) => {}
                }
            }
            (MountedContent::Scope(scope), Content::Scope(compose)) => {
                /* 重新声明的作用域闭包可能捕获了不同的属性。 */
                scope.compose = compose;
                scope.needs_compose = true;
                return self;
            }
            (MountedContent::Component(scope), Content::Component(component)) => {
                let owns_children =
                    self.children.len() == scope.declared_len && next.children.is_empty();
                let same = previous_layout == self.layout
                    && (owns_children || !next.children.is_empty())
                    && self.context.same_source(&previous_context)
                    && component.same_inputs(scope.component.as_ref());
                scope.component = component;
                scope.needs_compose |= !same;
                if same && owns_children {
                    /* 无外部子项时沿用组件自己声明的间距。若后代订阅已失效，刷新时会逐级撤销复用。 */
                    self.gap = previous_gap;
                    self.reuse_measurement = reusable && !scope.needs_compose;
                }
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

    /** 将此节点和后代使用的控件编号登记为待清理。 */
    fn remove(self, controls: &mut MountedControls) {
        for child in self.children {
            child.remove(controls);
        }
        if let Some(index) = self.content.index() {
            controls.remove(index);
        }
    }
}

/** 检查组件内部声明与调用方传入的子项是否发生身份冲突。 */
fn validate_component_children(id: &str, declared: &[Node], supplied: &[MountedNode]) {
    validate_children(id, declared);
    /* 调用方内容和组件内部内容共享父级，禁止两个来源声明相同的 ID。 */
    for child in declared {
        assert!(
            !supplied.iter().any(|existing| existing.id == child.id),
            "duplicate child ID {:?} in node {id:?}",
            child.id
        );
    }
}

/** 在同一逻辑父级内按身份匹配、复用或移除挂载项。 */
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
    /* 索引仅用于匹配位置，消失的节点按原顺序清理。 */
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
