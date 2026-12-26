/*! 协调长按、双击、重复触发和点击通知，保持单次操作只激活一个目标。 */

use super::Scene;
use crate::{ActivationEvent, ActivationKind, GestureHandlers, HitTest, InputSource, Sound};

/** 长按成立前需要持续按住的毫秒数。 */
const LONG_PRESS_MS: u64 = 500;
/** 允许第二次点击合并到前一次操作的最大间隔。 */
const DOUBLE_CLICK_MS: u64 = 300;
/** 判断双击时两次落点允许的逻辑距离。 */
const DOUBLE_CLICK_DISTANCE: f32 = 12.;

/** 尚未排除双击可能性的单次释放。目标卸载、取消或禁用时丢弃。 */
#[derive(Clone, Copy)]
pub(super) struct PendingClick {
    /** 等待确认的原始点击目标。 */
    pub index: usize,
    /** 首个点击的真实输入设备。 */
    source: InputSource,
    /** 首个点击抬起时的横坐标。 */
    x: f32,
    /** 首个点击抬起时的纵坐标。 */
    y: f32,
    /** 超过此时刻仍无匹配点击时提交单击。 */
    deadline: u64,
}

impl Scene {
    /** 检查控件或附加手势是否需要接收指针。 */
    pub(super) fn pointer_target(&self, index: usize) -> bool {
        self.controls.get(index).pointer_target()
            || self
                .controls
                .gestures(index)
                .is_some_and(GestureHandlers::interactive)
    }

    /** 判断当前目标是否声明了独立的长按动作。 */
    pub(super) fn has_long_press(&self, index: usize) -> bool {
        self.controls
            .gestures(index)
            .is_some_and(|handlers| handlers.long_press.is_some())
    }

    /** 观察链来自当前布局的逻辑归属。一次操作只通知目标及其祖先，不派发第二次点击。 */
    pub(super) fn notify_activation(
        &self,
        index: usize,
        source: InputSource,
        kind: ActivationKind,
    ) {
        let event = ActivationEvent {
            source,
            kind,
            role: self.controls.get(index).semantic_role(),
        };
        let mut current = Some(index);
        while let Some(target) = current {
            if let Some(observer) = self
                .controls
                .gestures(target)
                .and_then(|handlers| handlers.observer.as_ref())
            {
                observer(event);
            }
            current = self.placements[target].observer;
        }
    }

    /** 再次校验原始目标并分发已经确认的单击。 */
    fn deliver_click(&mut self, click: PendingClick) {
        let PendingClick {
            index,
            source,
            x,
            y,
            ..
        } = click;
        let placement = self.placements[index];
        if !self.input_enabled(index)
            || placement.hit_test == HitTest::Ignore
            || placement.visible.is_empty()
        {
            return;
        }
        let control = self.controls.get_mut(index);
        let activated = control.keyboard_pressable() && !control.accepts_text();
        let sound = control.activate_pointer(placement.bounds, placement.padding, x, y, source);
        self.sound.request(placement.feedback(sound));
        if activated {
            self.notify_activation(index, source, ActivationKind::Activate);
        }
        self.animations.schedule(index);
    }

    /** 将长按或双击交给唯一目标，并通知只读观察者。 */
    fn deliver_gesture(&mut self, index: usize, kind: ActivationKind) {
        let Some(handlers) = self.controls.gestures(index) else {
            return;
        };
        let action = match kind {
            ActivationKind::LongPress => &handlers.long_press,
            ActivationKind::DoubleClick => &handlers.double_click,
            _ => return,
        };
        let Some(action) = action else { return };
        action.borrow_mut()(self.pointer_source);
        self.notify_activation(index, self.pointer_source, kind);
        self.sound
            .request(self.placements[index].feedback(Some(Sound::Click)));
        self.animations.schedule(index);
    }

    /** 根据位置和时间决定立即激活、等待双击或合并两次点击。 */
    pub(super) fn complete_click(&mut self, index: usize, x: f32, y: f32) {
        let source = self.pointer_source;
        let current = PendingClick {
            index,
            x,
            y,
            source,
            deadline: self.now.saturating_add(DOUBLE_CLICK_MS),
        };
        let double = self
            .controls
            .gestures(index)
            .is_some_and(|handlers| handlers.double_click.is_some());
        if let Some(previous) = self.pending_click.take() {
            if double
                && previous.index == index
                && previous.source == source
                && previous.deadline > self.now
                && (previous.x - x).hypot(previous.y - y) <= DOUBLE_CLICK_DISTANCE
            {
                self.deliver_gesture(index, ActivationKind::DoubleClick);
                return;
            }
            self.deliver_click(previous);
        }
        if double {
            self.pending_click = Some(current);
        } else {
            self.deliver_click(current);
        }
    }

    /** 在双击窗口结束时送达单击并返回剩余等待时间。 */
    pub(super) fn advance_pending_click(&mut self) -> Option<u64> {
        let click = self.pending_click?;
        if !self.input_enabled(click.index)
            || self.placements[click.index].visible.is_empty()
            || !self
                .controls
                .gestures(click.index)
                .is_some_and(|actions| actions.double_click.is_some())
        {
            self.pending_click = None;
            return None;
        }
        if click.deadline > self.now {
            return Some(click.deadline - self.now);
        }
        self.pending_click = None;
        self.deliver_click(click);
        Some(0)
    }

    /** 达到长按阈值后只派发一次，并阻止重复激活。 */
    pub(super) fn advance_long_press(&mut self) -> Option<u64> {
        let gesture = self.gesture.as_ref()?;
        let index = gesture.index?;
        if gesture.repeated
            || gesture.captured
            || gesture.scrolling
            || gesture.pending_drag
            || !self.has_long_press(index)
            || self.hover != Some(index)
            || !self.input_enabled(index)
        {
            return None;
        }
        let (x, y) = self.cursor?;
        if (x - gesture.start_x).hypot(y - gesture.start_y) > 7. {
            return None;
        }
        let elapsed = self.now.saturating_sub(gesture.started_at);
        if elapsed < LONG_PRESS_MS {
            return Some(LONG_PRESS_MS - elapsed);
        }
        self.gesture.as_mut()?.repeated = true;
        self.deliver_gesture(index, ActivationKind::LongPress);
        Some(0)
    }
    /** 按窗口时钟检查需要持续按压才能出现的浮层。 */
    pub(super) fn advance_touch_hold(&mut self) -> Option<u64> {
        let gesture = self.gesture.as_ref()?;
        if gesture
            .index
            .is_some_and(|index| self.has_long_press(index))
        {
            return None;
        }
        if !self.touch_input
            || gesture.repeated
            || gesture.scrolling
            || gesture.captured
            || gesture
                .index
                .is_some_and(|i| self.controls.get(i).repeat_on_hold() || self.has_long_press(i))
        {
            return None;
        }
        let (x, y) = self.cursor?;
        if (x - gesture.start_x).abs() > 7. || (y - gesture.start_y).abs() > 7. {
            return None;
        }
        let delay = self
            .floating
            .iter()
            .rev()
            .find_map(|layer| {
                (layer.modal == self.active_modal
                    && layer.anchor.contains(gesture.start_x, gesture.start_y)
                    && layer.anchor.contains(x, y))
                .then_some(layer.spec.touch_hold)
                .flatten()
            })
            .or_else(|| {
                if self.active_modal.is_some() {
                    return None;
                }
                self.root
                    .tooltip_at(Some((x, y)), None, self.viewport)
                    .map(|_| self.resources.settings.get().tooltip_delay.max(500))
            })?;
        let elapsed = self.now.saturating_sub(gesture.started_at);
        if elapsed < delay {
            return Some(delay - elapsed);
        }
        self.gesture.as_mut()?.repeated = true;
        self.update_floating_presence();
        Some(0)
    }

    /** 处理仍有效的连发并计算下一次触发前的等待时间。 */
    pub(super) fn advance_repeat(&mut self) -> Option<u64> {
        if self
            .gesture
            .as_ref()?
            .index
            .is_some_and(|index| self.has_long_press(index))
        {
            return None;
        }
        let gesture = self.gesture.as_mut()?;
        let index = gesture.index?;
        if gesture.scrolling
            || gesture.captured
            || self.hover != Some(index)
            || !self.controls.get(index).repeat_on_hold()
            || self.placements[index].visible.is_empty()
        {
            return None;
        }
        if self.now < gesture.next_repeat {
            return Some(gesture.next_repeat - self.now);
        }
        /* 一帧至多执行一次，避免应用恢复后补发一串激活事件。 */
        gesture.next_repeat = self.now.saturating_add(90);
        let sound = self
            .controls
            .get_mut(index)
            .activate_from(self.pointer_source);
        if !gesture.repeated {
            self.sound.request(self.placements[index].feedback(sound));
        }
        gesture.repeated = true;
        self.notify_activation(index, self.pointer_source, ActivationKind::Repeat);
        Some(90)
    }
}
