//! 挂载场景的布局、输入分发与逐帧反馈。

use std::cell::RefCell;
use std::rc::Rc;

use crate::animation::Animations;
use crate::component::SoundOutput;
use crate::floating::FloatingEvents;
use crate::layout::{MountedNode, Placement};
pub(crate) use crate::mounted_controls::MountedControls;
use crate::{
    Bounds, Command, FrameObserver, InputSource, Key, Node, Pointer, Signal, Sound, VisualState,
};

#[derive(Default, Clone, Copy)]
struct Transition {
    from: f32,
    to: f32,
    at: u64,
}
impl Transition {
    fn value(self, time: u64) -> f32 {
        let t = (time.saturating_sub(self.at) as f32 / 100.0).min(1.0);
        self.from + (self.to - self.from) * (1.0 - (1.0 - t) * (1.0 - t))
    }
    fn target(&mut self, to: f32, time: u64) {
        if self.to != to {
            // 中途反向时，从当前显示进度继续插值。
            *self = Self {
                from: self.value(time),
                to,
                at: time,
            };
        }
    }
}

struct Gesture {
    index: Option<usize>,
    captured: bool,
    start_y: f32,
    start_x: f32,
    started_at: u64,
    start_scroll: f32,
    scrolling: bool,
}

/// 已挂载的组件树。布局、命中和绘制共用逻辑像素坐标。
pub struct Scene {
    root: MountedNode,
    controls: MountedControls,
    control_order: Vec<usize>,
    placements: Vec<Placement>,
    floating: Vec<FloatingEvents>,
    active_modal: Option<usize>,
    transitions: Vec<Transition>,
    active_transitions: Vec<usize>,
    animations: Animations,
    layout_observer: FrameObserver,
    placement_observer: FrameObserver,
    layout_invalid: bool,
    remeasure_all: bool,
    frame_waker: RefCell<Option<Rc<dyn Fn()>>>,
    viewport: Bounds,
    viewport_signal: Signal<Bounds>,
    scroll: f32,
    max_scroll: f32,
    focus: Option<usize>,
    focus_visible: bool,
    suspended_focus: Vec<(usize, bool)>,
    hover: Option<usize>,
    cursor: Option<(f32, f32)>,
    gesture: Option<Gesture>,
    released_at: Option<(f32, f32)>,
    now: u64,
    pointer_time: u64,
    frame_delay: Option<u64>,
    sound: Rc<SoundOutput>,
}
impl Scene {
    pub(crate) fn new(root: Node) -> Self {
        let mut controls = MountedControls::default();
        let viewport_signal = Signal::new(Bounds::default());
        let sound = Rc::new(SoundOutput::default());
        let root = root.into_mounted(&mut controls, viewport_signal.clone(), sound.clone());
        let mut scene = Self {
            root,
            controls,
            control_order: Vec::new(),
            placements: Vec::new(),
            floating: Vec::new(),
            active_modal: None,
            transitions: Vec::new(),
            active_transitions: Vec::new(),
            animations: Animations::default(),
            layout_observer: FrameObserver::default(),
            placement_observer: FrameObserver::default(),
            layout_invalid: true,
            remeasure_all: true,
            frame_waker: RefCell::new(None),
            viewport: Bounds::default(),
            viewport_signal,
            scroll: 0.0,
            max_scroll: 0.0,
            focus: None,
            focus_visible: false,
            suspended_focus: Vec::new(),
            hover: None,
            cursor: None,
            gesture: None,
            released_at: None,
            now: 0,
            pointer_time: 0,
            frame_delay: None,
            sound,
        };
        scene.sync_nodes();
        scene
    }

    pub fn set_frame_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        self.root.set_scope_waker(waker.as_ref());
        self.layout_observer.set_waker(waker.clone());
        self.placement_observer.set_waker(waker.clone());
        self.animations.set_waker(waker.clone());
        self.frame_waker.replace(waker);
    }

    /// 控件的自然尺寸若由外部非响应式状态改变，可显式请求重新测量。
    pub fn invalidate_layout(&mut self) {
        self.layout_invalid = true;
        self.remeasure_all = true;
        if let Some(wake) = self.frame_waker.get_mut() {
            wake();
        }
    }

    fn sync_nodes(&mut self) {
        let changed = self
            .root
            .refresh_scopes(&mut self.controls, self.frame_waker.get_mut().as_ref());
        let retired = self.controls.take_retired();
        let inserted = self.controls.take_inserted();
        let updated = self.controls.take_updated();
        if !changed && retired.is_empty() && inserted.is_empty() {
            return;
        }

        for index in retired {
            self.unmount_control(index);
            self.controls.release(index);
        }
        let count = self.controls.len();
        self.placements.resize(count, Placement::default());
        self.transitions.resize(count, Transition::default());
        self.control_order.clear();
        self.root
            .visit_controls(&mut |index| self.control_order.push(index));
        for index in inserted {
            let control = self.controls.get_mut(index);
            control.mount();
            if control.has_animation() {
                self.animations.register(index);
            }
        }
        for index in updated {
            if self.controls.get(index).has_animation() {
                self.animations.register(index);
            } else {
                self.animations.remove(index);
            }
        }
        self.layout_invalid = true;
        self.controls.flush_effects();
    }

    fn unmount_control(&mut self, index: usize) {
        if self
            .gesture
            .as_ref()
            .is_some_and(|g| g.index == Some(index))
        {
            self.cancel();
        }
        if self.focus == Some(index) {
            self.set_focus(None, false);
        }
        self.suspended_focus.retain(|(stored, _)| *stored != index);
        if self.hover == Some(index) {
            self.hover = None;
        }
        self.animations.remove(index);
        self.active_transitions.retain(|&id| id != index);
        self.transitions[index] = Transition::default();
        self.placements[index] = Placement::default();
        self.controls.get_mut(index).unmount();
    }

    pub fn layout(&mut self, viewport: Bounds) {
        let reveal_text = viewport.height < self.viewport.height && self.accepts_text();
        if self.viewport != viewport {
            self.layout_invalid = true;
            self.remeasure_all = true;
        }
        self.viewport = viewport;
        self.viewport_signal.set(viewport);
        self.sync_nodes();
        self.measure_if_needed();
        if reveal_text {
            self.reveal_focus();
        }
    }

    fn measure_if_needed(&mut self) {
        if !self.layout_invalid && !self.layout_observer.is_dirty() {
            if self.placement_observer.is_dirty() {
                self.arrange();
            }
            return;
        }
        self.layout_invalid = false;
        let remeasure_all = std::mem::take(&mut self.remeasure_all);
        self.layout_observer.track_isolated(|| {
            self.root
                .measure_frame(self.viewport, &self.controls, remeasure_all);
        });
        self.max_scroll = self.root.max_scroll();
        // 尺寸变化后先把滚动量限制在可滚动范围内，再更新控件位置。
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        self.arrange();
    }

    fn arrange(&mut self) {
        self.placement_observer.track_isolated(|| {
            self.root.arrange_frame(
                self.viewport,
                self.scroll,
                &mut self.placements,
                &self.controls,
                &mut self.floating,
            );
        });
        self.active_modal = self.floating.iter().rposition(|event| event.is_modal);
        for &index in &self.control_order {
            let bounds = self.placements[index].bounds;
            let record = self.controls.record_mut(index);
            if record.bounds != Some(bounds) {
                record.bounds = Some(bounds);
                record.control.layout_changed(bounds);
            }
        }
        self.update_modal_focus();
        self.update_hover();
        self.update_floating_presence();
    }

    fn update_modal_focus(&mut self) {
        if let Some(index) = self.focus
            && self.input_blocked(index)
        {
            // 遮罩打开时记住之前的焦点，暂时将键盘交给最上层。
            self.suspended_focus.push((index, self.focus_visible));
            self.focus_modal();
        }
        while let Some(&(index, visible)) = self.suspended_focus.last() {
            if self.input_blocked(index) {
                break;
            }
            self.suspended_focus.pop();
            if self.can_focus(index) {
                self.set_focus(Some(index), visible);
            }
        }
        if self.focus.is_none() && self.active_modal.is_some() {
            self.focus_modal();
        }
    }

    fn focus_modal(&mut self) {
        let first = self.control_order.iter().copied().find(|&candidate| {
            !self.placements[candidate].visible.is_empty() && self.can_focus(candidate)
        });
        self.set_focus(first, self.focus_visible);
    }

    /// 按 ID 路径查询当前布局边界，DSL 的匿名根节点可省略。
    pub fn bounds_for(&self, path: &[&str]) -> Option<Bounds> {
        self.root.lookup(path)
    }

    pub fn paint(&self, out: &mut Vec<Command>) {
        if self.viewport.is_empty() {
            return;
        }
        let paint_control = |index: usize, bounds, padding, out: &mut Vec<Command>| {
            let control = self.controls.get(index);
            let state = if control.disabled() {
                VisualState::default()
            } else {
                VisualState {
                    hovered: self.hover == Some(index),
                    focused: self.focus_visible && self.focus == Some(index),
                    press: self.transitions[index].value(self.now),
                    pointer: if self.hover == Some(index) {
                        self.cursor
                    } else {
                        None
                    },
                }
            };
            if let Some(padding) = padding {
                control.paint_with_padding(bounds, padding, state, out);
            } else {
                control.paint(bounds, state, out);
            }
            control.painted_child_offset(bounds, state)
        };
        out.push(Command::PushClip(self.viewport));
        self.root.paint_frame(self.viewport, out, &paint_control);
        out.push(Command::PopClip);
    }
    pub fn set_time(&mut self, ms: u64) {
        self.now = self.now.max(ms);
    }
    pub fn tick(&mut self, ms: u64) -> bool {
        self.set_time(ms);
        self.sync_nodes();
        self.measure_if_needed();
        self.cancel_disabled();
        self.active_transitions.retain(|&index| {
            let transition = self.transitions[index];
            transition.from != transition.to && self.now.saturating_sub(transition.at) < 100
        });
        let animated = self
            .animations
            .advance(self.now, &mut self.controls, &self.placements);
        // 滚动动画改变子视口位置，在本帧绘制前同步布局。
        self.measure_if_needed();
        let caret = self
            .focus
            .filter(|&index| !self.placements[index].visible.is_empty())
            .and_then(|index| self.controls.get_mut(index).advance_caret(self.now));
        self.frame_delay = if animated || !self.active_transitions.is_empty() {
            Some(0)
        } else {
            caret
        };
        self.frame_delay.is_some()
    }

    /// 返回最近一次推进动画后剩余的等待毫秒数。零表示下一帧。
    pub fn frame_delay(&self) -> Option<u64> {
        self.frame_delay
    }
    pub fn take_sound(&mut self) -> Option<Sound> {
        self.sound.take()
    }
    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        if !self.viewport.contains(x, y) {
            return None;
        }
        self.control_order.iter().rev().copied().find(|&index| {
            let placement = self.placements[index];
            let control = self.controls.get(index);
            !placement.focus_bounds.is_empty()
                && placement.visible.contains(x, y)
                && control.pointer_target()
                && self.input_enabled(index)
                && control.hit_test(placement.bounds, x, y)
        })
    }
    fn can_focus(&self, index: usize) -> bool {
        !self.placements[index].focus_bounds.is_empty()
            && self.controls.get(index).focusable()
            && self.input_enabled(index)
    }

    fn input_enabled(&self, index: usize) -> bool {
        if self.input_blocked(index) || self.controls.get(index).disabled() {
            return false;
        }
        let mut parent = self.placements[index].scroll_ancestor;
        while let Some(index) = parent {
            if self.controls.get(index).disabled() {
                return false;
            }
            parent = self.placements[index].scroll_ancestor;
        }
        true
    }

    fn input_blocked(&self, index: usize) -> bool {
        let placement = self.placements[index];
        placement.input_blocked || placement.modal != self.active_modal
    }

    fn child_scroll_at(&self, x: f32, y: f32) -> Option<usize> {
        self.control_order.iter().rev().copied().find(|&index| {
            let placement = self.placements[index];
            let control = self.controls.get(index);
            !placement.focus_bounds.is_empty()
                && placement.visible.contains(x, y)
                && control.scrolls_children()
                && self.input_enabled(index)
        })
    }

    fn wheel_at(&mut self, x: f32, y: f32, delta_y: f32) -> bool {
        let hit = self.hit(x, y);
        if let Some(index) = hit {
            if self.controls.get_mut(index).scroll(delta_y) {
                return true;
            }
        }
        let mut parent = hit
            .and_then(|index| self.placements[index].scroll_ancestor)
            .or_else(|| {
                self.child_scroll_at(x, y)
                    .filter(|index| Some(*index) != hit)
            });
        while let Some(index) = parent {
            if self.input_enabled(index) && self.controls.get_mut(index).scroll(delta_y) {
                return true;
            }
            parent = self.placements[index].scroll_ancestor;
        }
        false
    }

    fn begin_nested_scroll(
        &mut self,
        mut candidate: Option<usize>,
        start: (f32, f32),
        started_at: u64,
        event: Pointer,
    ) -> Option<usize> {
        while let Some(index) = candidate {
            if self.input_enabled(index)
                && self.adjust_pointer_at(
                    index,
                    Pointer::Down {
                        x: start.0,
                        y: start.1,
                    },
                    started_at,
                )
            {
                if self.adjust_pointer(index, event) {
                    return Some(index);
                }
                // 无法沿本次方向滚动时，将拖动交还给外层视口。
                self.adjust_pointer(index, Pointer::Cancel);
            }
            candidate = self.placements[index].scroll_ancestor;
        }
        None
    }
    fn scroll_to(&mut self, to: f32) -> bool {
        let next = to.clamp(0.0, self.max_scroll);
        if self.scroll == next {
            return false;
        }
        self.scroll = next;
        self.arrange();
        true
    }

    fn update_hover(&mut self) {
        self.hover = if self.released_at.is_none() {
            self.cursor.and_then(|(x, y)| self.hit(x, y))
        } else {
            None
        };
    }

    fn update_floating_presence(&self) {
        let focus = self
            .focus
            .filter(|_| self.focus_visible)
            .map(|index| self.placements[index].visible);
        for layer in &self.floating {
            if let Some(handler) = &layer.spec.presence {
                let enabled = layer.modal == self.active_modal;
                let hovered = enabled
                    && self.gesture.is_none()
                    && self.released_at.is_none()
                    && self
                        .cursor
                        .is_some_and(|(x, y)| layer.anchor.contains(x, y));
                let focused = enabled
                    && focus.is_some_and(|bounds| {
                        layer.anchor.contains(
                            bounds.x + bounds.width * 0.5,
                            bounds.y + bounds.height * 0.5,
                        )
                    });
                handler(hovered, focused);
            }
        }
    }

    fn set_focus(&mut self, index: Option<usize>, visible: bool) {
        if self.focus != index {
            if let Some(previous) = self.focus {
                self.controls.get_mut(previous).focus_changed(false);
            }
            if let Some(next) = index {
                self.controls.get_mut(next).focus_changed(true);
            }
            self.focus = index;
        }
        self.focus_visible = visible && index.is_some();
    }

    fn reveal_focus(&mut self) {
        if let Some(index) = self.focus {
            self.reveal(index);
        }
    }

    fn reveal(&mut self, index: usize) -> bool {
        let mut bounds = self.placements[index].focus_bounds;
        let mut parent = self.placements[index].scroll_ancestor;
        let mut changed = false;
        // 先调整最近的滚动容器，再将当前可见的目标区域交给外层容器。
        while let Some(scroller) = parent {
            let placement = self.placements[scroller];
            if let Some(viewport) = placement.scroll_viewport {
                let previous = self.placements[index].bounds.y;
                if self
                    .controls
                    .get_mut(scroller)
                    .scroll_to_reveal(viewport, bounds)
                {
                    self.arrange();
                    bounds.y += self.placements[index].bounds.y - previous;
                    changed = true;
                }
                bounds = bounds.intersect(viewport);
            }
            parent = placement.scroll_ancestor;
        }
        if bounds.is_empty() || self.active_modal.is_some() {
            return changed;
        }
        let viewport = self.root.focus_viewport();
        if bounds.y < viewport.y {
            changed |= self.scroll_to(self.scroll + bounds.y - viewport.y);
        } else if bounds.y + bounds.height > viewport.y + viewport.height {
            changed |= self
                .scroll_to(self.scroll + bounds.y + bounds.height - viewport.y - viewport.height);
        }
        changed
    }
    fn adjust_pointer(&mut self, i: usize, event: Pointer) -> bool {
        self.adjust_pointer_at(i, event, self.pointer_time)
    }

    fn adjust_pointer_at(&mut self, i: usize, event: Pointer, now: u64) -> bool {
        let placement = self.placements[i];
        let control = self.controls.get_mut(i);
        let handled = if let Some(padding) = placement.padding {
            control.adjust_pointer_with_padding(placement.bounds, padding, event, now)
        } else {
            control.adjust_pointer(placement.bounds, event, now)
        };
        self.sound.request(control.take_pointer_sound());
        self.animations.schedule(i);
        handled
    }

    fn press_to(&mut self, index: usize, to: f32) {
        self.transitions[index].target(to, self.now);
        self.schedule_press(index);
    }

    fn schedule_press(&mut self, index: usize) {
        let transition = self.transitions[index];
        if transition.from != transition.to && !self.active_transitions.contains(&index) {
            self.active_transitions.push(index);
        }
    }
    fn cancel(&mut self) -> bool {
        let active = self.gesture.is_some() || self.hover.is_some();
        if let Some((i, captured)) = self
            .gesture
            .take()
            .and_then(|g| g.index.map(|index| (index, g.captured)))
        {
            // 清除禁用控件的残余按压状态，重新启用时从静止状态绘制。
            if self.controls.get(i).disabled() {
                self.transitions[i] = Transition::default();
            } else {
                self.press_to(i, 0.0);
            }
            if captured {
                self.adjust_pointer(i, Pointer::Cancel);
            }
        }
        self.hover = None;
        self.cursor = None;
        self.released_at = None;
        active
    }
    fn cancel_disabled(&mut self) -> bool {
        let disabled = |index: Option<usize>| index.is_some_and(|index| !self.input_enabled(index));
        let captured = self
            .gesture
            .as_ref()
            .and_then(|gesture| gesture.index)
            .is_some_and(|index| {
                !self.input_enabled(index) || !self.controls.get(index).pointer_target()
            });
        let focused = self.focus.is_some_and(|index| {
            !self.input_enabled(index) || !self.controls.get(index).focusable()
        });
        let hovered = disabled(self.hover);
        if captured {
            self.cancel();
        }
        if focused {
            self.set_focus(None, false);
        }
        if hovered {
            self.hover = None;
        }
        captured || focused || hovered
    }
    pub fn pointer(&mut self, event: Pointer) -> bool {
        self.pointer_at(event, self.now)
    }

    /// 使用设备提供的采样时间分发事件，绘制时间单独保持单调递增。
    pub fn pointer_at(&mut self, event: Pointer, event_ms: u64) -> bool {
        self.set_time(event_ms);
        self.pointer_time = self.pointer_time.max(event_ms);
        self.sync_nodes();
        self.measure_if_needed();
        let changed = self.cancel_disabled();
        let handled = self.dispatch_pointer(event);
        self.update_floating_presence();
        // 回调可能在分发期间禁用控件，结束前再次检查捕获状态。
        self.cancel_disabled() || handled || changed
    }
    fn dispatch_pointer(&mut self, event: Pointer) -> bool {
        match event {
            Pointer::Cancel => self.cancel(),
            Pointer::Scroll { delta_y } => {
                if !delta_y.is_finite() {
                    return false;
                }
                if let Some((x, y)) = self.cursor {
                    if self.wheel_at(x, y, delta_y) {
                        return true;
                    }
                }
                self.active_modal.is_some() || self.scroll_to(self.scroll - delta_y)
            }
            Pointer::Down { x, y } => {
                let changed = self.cancel() | self.focus_visible;
                if let Some(modal) = self.active_modal.map(|index| &self.floating[index])
                    && !modal.surface.contains(x, y)
                    && !self.floating.iter().any(|layer| {
                        layer.modal == self.active_modal && layer.surface.contains(x, y)
                    })
                {
                    // 遮罩消费点击，关闭后也不会把本次按下交给背景。
                    if let Some(handler) = &modal.spec.outside {
                        handler();
                    }
                    return true;
                }
                let index = self.hit(x, y);
                if let Some(layer) = self.floating.iter().rev().find(|layer| {
                    layer.modal == self.active_modal
                        && !layer.is_modal
                        && !layer.surface.is_empty()
                        && layer.spec.outside.is_some()
                }) && !layer.contains(x, y)
                    && let Some(handler) = &layer.spec.outside
                {
                    handler();
                }
                let floating_retains_focus = self
                    .floating
                    .iter()
                    .rev()
                    .find(|layer| layer.modal == self.active_modal && layer.surface.contains(x, y))
                    .is_some_and(|layer| layer.spec.retains_focus);
                if !floating_retains_focus
                    && !index.is_some_and(|index| self.controls.get(index).keeps_pointer_focus())
                {
                    self.set_focus(index.filter(|&index| self.can_focus(index)), false);
                }
                if !self.viewport.contains(x, y) {
                    return changed;
                }
                self.cursor = Some((x, y));
                self.hover = index;
                let mut scroller = index
                    .filter(|&i| self.controls.get(i).scrolls_children())
                    .or_else(|| index.and_then(|i| self.placements[i].scroll_ancestor))
                    .or_else(|| self.child_scroll_at(x, y));
                while let Some(i) = scroller {
                    self.controls.get_mut(i).stop_scroll_inertia();
                    scroller = self.placements[i].scroll_ancestor;
                }
                let captured = index.is_some_and(|i| self.controls.get(i).captures_pointer());
                self.gesture = Some(Gesture {
                    index,
                    captured,
                    start_y: y,
                    start_x: x,
                    started_at: self.pointer_time,
                    start_scroll: self.scroll,
                    scrolling: false,
                });
                if let Some(i) = index {
                    self.press_to(i, 1.0);
                    if captured {
                        self.adjust_pointer(i, event);
                    }
                }
                true
            }
            Pointer::Move { x, y } => {
                if self.released_at == Some((x, y)) {
                    return false;
                }
                self.released_at = None;
                let hit = self.hit(x, y);
                let changed = self.hover != hit
                    || (self.cursor != Some((x, y))
                        && hit.is_some_and(|i| self.controls.get(i).tracks_pointer()));
                self.cursor = Some((x, y));
                self.hover = hit;
                let Some(g) = self.gesture.as_ref() else {
                    return changed;
                };
                // 滑块捕获指针后，即使指针移出控件也继续处理拖动。
                if let Some(i) = g.index.filter(|_| g.captured) {
                    return self.adjust_pointer(i, event) || changed;
                }
                let start = (g.start_x, g.start_y);
                if !g.scrolling && (y - start.1).abs() > 7.0 {
                    let previous = g.index;
                    let scroller = g
                        .index
                        .and_then(|index| self.placements[index].scroll_ancestor)
                        .or_else(|| self.child_scroll_at(start.0, start.1));
                    if let Some(index) =
                        self.begin_nested_scroll(scroller, start, g.started_at, event)
                    {
                        if let Some(previous) = previous {
                            self.press_to(previous, 0.0);
                        }
                        if self.accepts_text() {
                            self.set_focus(None, false);
                        }
                        let gesture = self.gesture.as_mut().unwrap();
                        gesture.index = Some(index);
                        gesture.captured = true;
                        return true;
                    }
                }
                let g = self.gesture.as_ref().unwrap();
                if self.active_modal.is_none()
                    && (g.scrolling || (self.max_scroll > 0.0 && (y - g.start_y).abs() > 7.0))
                {
                    let dest = g.start_scroll + g.start_y - y;
                    if let Some(i) = g.index {
                        self.press_to(i, 0.0);
                    }
                    self.gesture.as_mut().unwrap().scrolling = true;
                    if self.accepts_text() {
                        self.set_focus(None, false);
                    }
                    self.scroll_to(dest);
                    return true;
                }
                if let Some(i) = g.index {
                    self.press_to(i, if Some(i) == hit { 1.0 } else { 0.0 });
                }
                changed
            }
            Pointer::Up { x, y } => {
                let Some(g) = self.gesture.take() else {
                    return false;
                };
                let released_over = self.hit(x, y);
                self.hover = None;
                self.cursor = Some((x, y));
                self.released_at = Some((x, y));
                if let Some(i) = g.index {
                    self.press_to(i, 0.0);
                    if !g.scrolling {
                        if g.captured {
                            self.adjust_pointer(i, event);
                        } else if released_over == Some(i) {
                            let placement = self.placements[i];
                            let control = self.controls.get_mut(i);
                            let sound = if let Some(padding) = placement.padding {
                                control.activate_pointer_with_padding(
                                    placement.bounds,
                                    padding,
                                    x,
                                    y,
                                )
                            } else {
                                control.activate_pointer(placement.bounds, x, y)
                            };
                            self.sound.request(sound);
                            self.animations.schedule(i);
                        }
                    }
                }
                true
            }
        }
    }
    pub fn key(&mut self, key: Key) -> bool {
        self.sync_nodes();
        self.measure_if_needed();
        let changed = self.cancel_disabled();
        let handled = self.dispatch_key(key);
        self.update_floating_presence();
        self.cancel_disabled() || handled || changed
    }

    pub fn accepts_text(&self) -> bool {
        self.focus.is_some_and(|index| {
            self.controls.get(index).accepts_text() && self.input_enabled(index)
        })
    }

    /// 焦点接受输入并允许换行时返回 true。
    pub fn text_multiline(&self) -> bool {
        self.accepts_text()
            && self
                .focus
                .is_some_and(|index| self.controls.get(index).text_multiline())
    }

    pub fn input_text(&mut self, text: &str) -> bool {
        self.sync_nodes();
        self.measure_if_needed();
        self.cancel_disabled();
        if !self.accepts_text() {
            return false;
        }
        self.focus
            .is_some_and(|index| self.controls.get_mut(index).input_text(text))
    }

    fn dispatch_key(&mut self, key: Key) -> bool {
        let focus = self.focus.map(|index| self.placements[index].visible);
        for layer in self.floating.iter().rev() {
            if layer.modal != self.active_modal {
                continue;
            }
            let Some(handler) = &layer.spec.key else {
                continue;
            };
            let escape = key == Key::Escape && !layer.surface.is_empty();
            if escape || layer.is_modal || focus.is_some_and(|bounds| layer.has_focus(bounds)) {
                let (handled, sound) = handler(key);
                self.sound.request(sound);
                if handled {
                    return true;
                }
            }
        }
        if key == Key::Escape {
            let layer = self.control_order.iter().rev().copied().find(|&index| {
                !self.placements[index].visible.is_empty()
                    && self.input_enabled(index)
                    && self.controls.get(index).has_escape_handler()
            });
            if let Some(index) = layer {
                return self.controls.get_mut(index).escape();
            }
        }
        if self
            .focus
            .is_some_and(|index| self.controls.get_mut(index).handle_key(key))
        {
            return true;
        }
        match key {
            Key::Tab | Key::BackTab => {
                let count = self.control_order.len();
                if count == 0 {
                    return false;
                }
                let reverse = key == Key::BackTab;
                let mut i = self
                    .control_order
                    .iter()
                    .position(|&index| Some(index) == self.focus)
                    .unwrap_or(if reverse { 0 } else { count - 1 });
                let mut changed = false;
                for _ in 0..count {
                    i = if reverse {
                        (i + count - 1) % count
                    } else {
                        (i + 1) % count
                    };
                    let index = self.control_order[i];
                    if self.can_focus(index) {
                        // 先确认目标可以滚入视野，跳过被固定容器彻底裁掉的控件。
                        changed |= self.reveal(index);
                        if self.placements[index].visible.is_empty() {
                            continue;
                        }
                        self.set_focus(Some(index), true);
                        // 失焦会关闭旧控件的列表，按最新布局调整新焦点。
                        self.measure_if_needed();
                        self.reveal_focus();
                        return true;
                    }
                }
                changed
            }
            Key::Escape => {
                let changed = self.cancel();
                let focused = self.focus.is_some();
                self.set_focus(None, false);
                focused || changed
            }
            _ => {
                let Some(i) = self.focus else {
                    return false;
                };
                if matches!(key, Key::Space | Key::Enter) {
                    if !self.controls.get(i).keyboard_pressable() {
                        return false;
                    }
                    let sound = self
                        .controls
                        .get_mut(i)
                        .activate_from(InputSource::Keyboard);
                    self.sound.request(sound);
                    self.transitions[i] = Transition {
                        from: 1.0,
                        to: 0.0,
                        at: self.now,
                    };
                    self.schedule_press(i);
                    self.animations.schedule(i);
                    true
                } else {
                    // 与指针提交保持相同顺序，在回调改动控件状态前取得音效。
                    let control = self.controls.get_mut(i);
                    let cue = control.adjustment_sound();
                    if !control.adjust(key) {
                        return false;
                    }
                    self.sound.request(cue);
                    self.animations.schedule(i);
                    true
                }
            }
        }
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        self.set_frame_waker(None);
        let mut order = std::mem::take(&mut self.control_order);
        while let Some(index) = order.pop() {
            self.unmount_control(index);
            self.controls.release(index);
        }
    }
}
