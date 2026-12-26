/*! 统一换算鼠标、触屏和笔的坐标，协调命中、拖动、滚动与取消。 */

use super::{Gesture, Scene, Tween};
use crate::{InputSource, Pointer, SemanticRole};

impl Scene {
    /** 按可见层级和命中优先级查找最上方有效控件。 */
    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.hit_for(x, y, self.touch_input)
    }

    /** 使用指定的输入来源执行纯命中查询，不改写活动手势。 */
    pub(super) fn hit_for(&self, x: f32, y: f32, touch: bool) -> Option<usize> {
        if !self.viewport.contains(x, y) {
            return None;
        }
        let layer = self.touch_layer(x, y, touch);
        /* 真实命中始终优先。触摸落在禁用控件上也不能误按相邻按钮。 */
        for &index in self.control_order.iter().rev() {
            let placement = self.placements[index];
            let control = self.controls.get(index);
            if (!touch || placement.layer == layer)
                && placement.hit_test != crate::HitTest::Ignore
                && !placement.focus_bounds.is_empty()
                && placement.visible.contains(x, y)
                && !self.input_blocked(index)
            {
                let hit = self.pointer_target(index) && control.hit_test(placement.bounds, x, y);
                if placement.hit_test == crate::HitTest::Block
                    && (!hit || !self.input_enabled(index))
                {
                    return None;
                }
                if !hit {
                    continue;
                }
                if let Some(scroller) = self.hit_scroll_overlay(placement.scroll_ancestor, x, y) {
                    return Some(scroller);
                }
                if self.input_enabled(index) {
                    return Some(index);
                }
                if touch {
                    return None;
                }
            }
        }
        if touch {
            return self.nearest_touch_target(x, y, layer);
        }
        None
    }

    /** 优先查找覆盖在内容上的滚动条等交互区域。 */
    fn hit_scroll_overlay(&self, mut ancestor: Option<usize>, x: f32, y: f32) -> Option<usize> {
        let mut target = None;
        while let Some(index) = ancestor {
            let placement = self.placements[index];
            /* 外层视口的前景最后绘制，重叠时优先捕获滑块。 */
            if placement.hit_test != crate::HitTest::Ignore
                && placement.visible.contains(x, y)
                && self
                    .controls
                    .get(index)
                    .scroll_input()
                    .is_some_and(|scroll| scroll.hit_overlay(x, y))
                && self.input_enabled(index)
            {
                target = Some(index);
            }
            ancestor = placement.scroll_ancestor;
        }
        target
    }

    /** 确定手指扩展命中范围不能越过的浮层边界。 */
    fn touch_layer(&self, x: f32, y: f32, touch: bool) -> Option<usize> {
        if !touch {
            return None;
        }
        self.floating
            .iter()
            .rposition(|layer| layer.modal == self.active_modal && layer.surface.contains(x, y))
    }

    /** 只在同一个可见滚动区域的空隙内扩展小控件。重合时优先距离最近的上层节点。 */
    fn nearest_touch_target(&self, x: f32, y: f32, layer: Option<usize>) -> Option<usize> {
        /** 为手指命中扩展小目标时使用的最小边长。 */
        const TOUCH_SIDE: f32 = 44.0;
        let scroll = self.scroll_target(x, y, true);
        let mut nearest = None;
        let mut closest = f32::INFINITY;
        if let Some(parent) = scroll
            && !self.placements[parent]
                .scroll_viewport
                .is_some_and(|area| area.contains(x, y))
        {
            return None;
        }
        for &index in self.control_order.iter().rev() {
            let p = self.placements[index];
            if p.hit_test == crate::HitTest::Ignore
                || p.layer != layer
                || p.scroll_ancestor != scroll
                || p.visible.is_empty()
                || p.focus_bounds.is_empty()
                || p.bounds.contains(x, y)
            {
                continue;
            }
            let pad_x = ((TOUCH_SIDE - p.bounds.width) * 0.5).max(0.0);
            let pad_y = ((TOUCH_SIDE - p.bounds.height) * 0.5).max(0.0);
            let dx = (p.visible.x - x)
                .max(x - p.visible.x - p.visible.width)
                .max(0.0);
            let dy = (p.visible.y - y)
                .max(y - p.visible.y - p.visible.height)
                .max(0.0);
            let distance = dx * dx + dy * dy;
            if dx > pad_x || dy > pad_y || distance >= closest {
                continue;
            }
            let target = self.controls.get(index);
            if !self.pointer_target(index)
                || !self.input_enabled(index)
                || matches!(
                    target.semantic_role(),
                    Some(SemanticRole::ScrollView | SemanticRole::Backdrop)
                )
            {
                continue;
            }
            nearest = Some(index);
            closest = distance;
        }
        nearest
    }

    /** 选项卡等组合控件还会在内部判定具体子项。只对扩展命中点投影，拖动保留原始坐标。 */
    fn touch_position(&self, index: usize, x: f32, y: f32) -> (f32, f32) {
        let placement = self.placements[index];
        if !self.touch_input || placement.bounds.contains(x, y) {
            return (x, y);
        }
        let area = placement
            .padding
            .unwrap_or_default()
            .apply(placement.bounds)
            .intersect(placement.visible);
        if area.is_empty() {
            return (x, y);
        }
        (
            x.clamp(area.x, (area.x + area.width).next_down().max(area.x)),
            y.clamp(area.y, (area.y + area.height).next_down().max(area.y)),
        )
    }

    /** 查找坐标下最内层的可滚动视口。 */
    fn child_scroll_at(&self, x: f32, y: f32) -> Option<usize> {
        self.scroll_target(x, y, self.touch_input)
    }

    /** 手指扩展命中不得越过不同滚动视口或遮罩边界。 */
    fn scroll_target(&self, x: f32, y: f32, touch: bool) -> Option<usize> {
        let layer = self.touch_layer(x, y, touch);
        self.control_order.iter().rev().copied().find(|&index| {
            let placement = self.placements[index];
            let control = self.controls.get(index);
            (!touch || placement.layer == layer)
                && placement.hit_test != crate::HitTest::Ignore
                && !placement.focus_bounds.is_empty()
                && placement.visible.contains(x, y)
                && control.scrolls_children()
                && self.input_enabled(index)
        })
    }

    /** 从命中视口向外逐层尝试消费滚轮输入。 */
    fn wheel_at(&mut self, x: f32, y: f32, delta_y: f32) -> bool {
        let hit = self.hit(x, y);
        if let Some(index) = hit
            && self.controls.get_mut(index).scroll(delta_y)
        {
            return true;
        }
        /* 已命中的滑块只向上交接滚轮，避免外层到达边界后滚动被它覆盖的列表。 */
        let mut parent = match hit {
            Some(index) => self.placements[index].scroll_ancestor,
            None => self.child_scroll_at(x, y),
        };
        while let Some(index) = parent {
            if self.input_enabled(index) && self.controls.get_mut(index).scroll(delta_y) {
                return true;
            }
            parent = self.placements[index].scroll_ancestor;
        }
        false
    }

    /** 在确认滚动方向后将拖动交给合适的滚动祖先。 */
    fn begin_nested_scroll(
        &mut self,
        mut candidate: Option<usize>,
        start: (f32, f32),
        started_at: u64,
        event: Pointer,
    ) -> Option<usize> {
        let horizontal = matches!(event,Pointer::Move{x,y} if (x-start.0).abs()>(y-start.1).abs());
        while let Some(index) = candidate {
            if self
                .controls
                .get(index)
                .scroll_input()
                .is_some_and(|scroll| scroll.horizontal() == horizontal)
                && self.input_enabled(index)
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
                /* 无法沿本次方向滚动时，将拖动交还给外层视口。 */
                self.adjust_pointer(index, Pointer::Cancel);
            }
            candidate = self.placements[index].scroll_ancestor;
        }
        None
    }
    /** 将窗口滚动位置限制在实际范围并刷新摆放。 */
    pub(super) fn scroll_to(&mut self, to: f32) -> bool {
        let next = to.clamp(0.0, self.max_scroll);
        if self.scroll == next {
            return false;
        }
        self.scroll = next;
        self.arrange();
        true
    }

    /** 按当前布局和指针重新确定悬停目标。 */
    pub(super) fn update_hover(&mut self) {
        self.hover = if self.released_at.is_none() {
            self.cursor.and_then(|(x, y)| self.hit(x, y))
        } else {
            None
        };
    }

    /** 把锚点与弹层的悬停、焦点变化传给对应处理器。 */
    pub(super) fn update_floating_presence(&self) {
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
                let held = enabled
                    && self.touch_input
                    && layer.spec.touch_hold.is_some()
                    && self.gesture.as_ref().is_some_and(|g| {
                        g.repeated
                            && !g.scrolling
                            && !g.captured
                            && !g.index.is_some_and(|i| {
                                self.controls.get(i).repeat_on_hold() || self.has_long_press(i)
                            })
                            && layer.anchor.contains(g.start_x, g.start_y)
                    })
                    && self
                        .cursor
                        .is_some_and(|(x, y)| layer.anchor.contains(x, y));
                handler(hovered && !self.touch_input, focused, held);
            }
        }
    }

    /** 按当前事件时间处理范围调节或滚动输入。 */
    fn adjust_pointer(&mut self, i: usize, event: Pointer) -> bool {
        self.adjust_pointer_at(i, event, self.pointer_time)
    }

    /** 向指定控件转发带时间的指针动作，并消费此操作的反馈。 */
    fn adjust_pointer_at(&mut self, i: usize, event: Pointer, now: u64) -> bool {
        let placement = self.placements[i];
        let control = self.controls.get_mut(i);
        let handled = control.adjust_pointer(
            placement.bounds,
            placement.padding,
            event,
            now,
            self.pointer_source,
        );
        let sound = control.take_pointer_sound();
        self.sound.request(self.placements[i].feedback(sound));
        self.animations.schedule(i);
        handled
    }

    /** 结束持有的手势和悬停，清除禁用目标的按压效果。 */
    pub(super) fn cancel(&mut self) -> bool {
        let active = self.gesture.is_some() || self.hover.is_some();
        if let Some((i, captured)) = self
            .gesture
            .take()
            .and_then(|g| g.index.map(|index| (index, g.captured)))
        {
            /* 清除禁用控件的残余按压状态，重新启用时从静止状态绘制。 */
            if self.controls.get(i).disabled() {
                self.transitions[i] = Tween::default();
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
    /** 及时释放失效目标上的焦点、捕获或待处理点击。 */
    pub(super) fn cancel_disabled(&mut self) -> bool {
        let disabled = |index: Option<usize>| index.is_some_and(|index| !self.input_enabled(index));
        let captured = self
            .gesture
            .as_ref()
            .and_then(|gesture| gesture.index)
            .is_some_and(|index| {
                self.placements[index].hit_test == crate::HitTest::Ignore
                    || !self.input_enabled(index)
                    || !self.pointer_target(index)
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
    /** 以当前场景时刻提交鼠标动作。坐标使用宿主提供的视口单位。 */
    pub fn pointer(&mut self, event: Pointer) -> bool {
        self.pointer_at(event, self.now)
    }

    /** 使用设备提供的采样时间分发事件，绘制时间单独保持单调递增。 */
    pub fn pointer_at(&mut self, event: Pointer, event_ms: u64) -> bool {
        self.input_at(event, event_ms, InputSource::Mouse)
    }

    /** 手指输入使用独立的最小命中区域。鼠标和手写笔沿用精确坐标。 */
    pub fn touch_at(&mut self, event: Pointer, event_ms: u64) -> bool {
        self.input_at(event, event_ms, InputSource::Touch)
    }

    /** 精确定位的手写笔，避免套用手指的扩展触摸区域。 */
    pub fn pen_at(&mut self, event: Pointer, event_ms: u64) -> bool {
        self.input_at(event, event_ms, InputSource::Pen)
    }

    /** 统一处理输入来源、坐标换算和时序，分发前后复查目标有效性。 */
    fn input_at(&mut self, event: Pointer, event_ms: u64, source: InputSource) -> bool {
        if self.suspended {
            return false;
        }
        if self.gesture.is_none() || matches!(event, Pointer::Down { .. }) {
            self.pointer_source = source;
            self.touch_input = source == InputSource::Touch;
        }
        let scale = self.ui_scale;
        let event = match event {
            Pointer::Down { x, y } => Pointer::Down {
                x: x / scale,
                y: y / scale,
            },
            Pointer::Move { x, y } => Pointer::Move {
                x: x / scale,
                y: y / scale,
            },
            Pointer::Up { x, y } => Pointer::Up {
                x: x / scale,
                y: y / scale,
            },
            Pointer::Scroll { delta_y } => Pointer::Scroll {
                delta_y: delta_y / scale,
            },
            Pointer::Cancel => Pointer::Cancel,
        };
        self.set_time(event_ms);
        self.pointer_time = self.pointer_time.max(event_ms);
        self.sync_nodes();
        self.measure_if_needed();
        let changed = self.cancel_disabled();
        if !matches!(event, Pointer::Cancel) {
            self.advance_pending_click();
            if matches!(event, Pointer::Up { .. }) {
                self.advance_long_press();
            }
        }
        let handled = self.dispatch_pointer(event);
        self.update_floating_presence();
        /* 回调可能在分发期间禁用控件，结束前再次检查捕获状态。 */
        self.cancel_disabled() || handled || changed
    }
    /** 按动作类型分派点击、拖动、捕获取消或嵌套滚动。 */
    fn dispatch_pointer(&mut self, event: Pointer) -> bool {
        match event {
            Pointer::Cancel => self.pending_click.take().is_some() | self.cancel(),
            Pointer::Scroll { delta_y } => {
                if !delta_y.is_finite() {
                    return false;
                }
                if let Some((x, y)) = self.cursor
                    && self.wheel_at(x, y, delta_y)
                {
                    return true;
                }
                self.active_modal.is_some() || self.scroll_to(self.scroll - delta_y)
            }
            Pointer::Down { x, y } => {
                let changed = self.cancel() | self.focus_visible;
                let outside_modal = self.active_modal.is_some()
                    && !self.floating.iter().any(|layer| {
                        layer.modal == self.active_modal && layer.surface.contains(x, y)
                    });
                /* 同一按下只关闭最上方可响应的层。菜单在弹窗上方时先处理菜单。 */
                if let Some(layer) = self.floating.iter().rev().find(|layer| {
                    layer.modal == self.active_modal
                        && !layer.is_modal
                        && !layer.surface.is_empty()
                        && layer.spec.outside.is_some()
                }) && !layer.contains(x, y)
                    && let Some(handler) = &layer.spec.outside
                {
                    handler();
                    if outside_modal || layer.spec.consume_outside {
                        return true;
                    }
                } else if outside_modal {
                    if let Some(handler) = self
                        .active_modal
                        .and_then(|i| self.floating[i].spec.outside.as_ref())
                    {
                        handler();
                    }
                    return true;
                }
                let index = self.hit(x, y);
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
                let pending_drag = captured
                    && self.touch_input
                    && index.is_some_and(|index| {
                        self.controls.get(index).horizontal_drag()
                            && (self.placements[index].scroll_ancestor.is_some()
                                || self.max_scroll > 0.)
                    });
                let captured = captured && !pending_drag;
                self.gesture = Some(Gesture {
                    index,
                    pending_drag,
                    captured,
                    start_y: y,
                    start_x: x,
                    started_at: self.pointer_time,
                    next_repeat: self.now.saturating_add(400),
                    repeated: false,
                    start_scroll: self.scroll,
                    scrolling: false,
                });
                if let Some(i) = index {
                    self.press_to(i, 1.0);
                    if captured {
                        let (x, y) = self.touch_position(i, x, y);
                        self.adjust_pointer(i, Pointer::Down { x, y });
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
                    if changed
                        && !self.touch_input
                        && let Some(index) = hit
                    {
                        self.controls.get_mut(index).pointer_hover(x, y);
                    }
                    return changed;
                };
                if g.pending_drag
                    && let Some(index) = g.index
                {
                    let dx = (x - g.start_x).abs();
                    let dy = (y - g.start_y).abs();
                    if dx.max(dy) <= 7. {
                        return changed;
                    }
                    let (start_x, start_y, started_at) = (g.start_x, g.start_y, g.started_at);
                    let gesture = self.gesture.as_mut().unwrap();
                    gesture.pending_drag = false;
                    if dx > dy {
                        /* 补发原始按下位置，分段滑块仍可保留抓取滑块时的指针偏移。 */
                        gesture.captured = true;
                        let (x, y) = self.touch_position(index, start_x, start_y);
                        self.adjust_pointer_at(index, Pointer::Down { x, y }, started_at);
                        self.adjust_pointer(index, event);
                        return true;
                    }
                    /* 纵向手势交给下方的滚动分发。到达滚动边界时也不回写滑块。 */
                    gesture.index = None;
                    self.press_to(index, 0.);
                }
                let g = self.gesture.as_ref().unwrap();
                /* 滑块捕获指针后，即使指针移出控件也继续处理拖动。 */
                if let Some(i) = g.index.filter(|_| g.captured) {
                    return self.adjust_pointer(i, event) || changed;
                }
                let start = (g.start_x, g.start_y);
                if !g.scrolling && (y - start.1).abs().max((x - start.0).abs()) > 7.0 {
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
                        let (x, y) = if released_over == Some(i) {
                            self.touch_position(i, x, y)
                        } else {
                            (x, y)
                        };
                        if g.pending_drag {
                            let dx = (x - g.start_x).abs();
                            let dy = (y - g.start_y).abs();
                            if !g.repeated && (dx > dy || (dy <= 7. && released_over == Some(i))) {
                                let (start_x, start_y) =
                                    self.touch_position(i, g.start_x, g.start_y);
                                self.adjust_pointer_at(
                                    i,
                                    Pointer::Down {
                                        x: start_x,
                                        y: start_y,
                                    },
                                    g.started_at,
                                );
                                self.adjust_pointer(i, Pointer::Up { x, y });
                            }
                        } else if g.captured {
                            self.adjust_pointer(i, Pointer::Up { x, y });
                        } else if released_over == Some(i) && !g.repeated {
                            self.complete_click(i, x, y);
                        }
                    }
                }
                true
            }
        }
    }
}
