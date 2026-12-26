/*! 推进时间线、合并下一帧请求并录制当前场景的绘制命令。 */

use super::Scene;
use crate::{Bounds, Command, Easing, MotionSpec, VisualState};

/** 指针和键盘反馈共用的按压时长和缓动。 */
const PRESS: MotionSpec = MotionSpec::new(100, Easing::EaseOut);

impl Scene {
    /** 最近一帧实际复用了多少图元及绘制命令。 */
    pub fn paint_stats(&self) -> crate::PaintStats {
        self.paint_stats.get()
    }

    /** 将当前可见内容、浮层与交互反馈追加到绘制命令列表。 */
    pub fn paint(&self, out: &mut Vec<Command>) {
        self.paint_stats.set(Default::default());
        if self.viewport.is_empty() {
            return;
        }
        let settings = self.resources.settings.get();
        let paint_control = |index: usize, bounds, padding, out: &mut Vec<Command>| {
            let control = self.controls.get(index);
            let border_edges = self.placements[index].border_edges;
            let border_mask = self.placements[index].border_mask;
            let state = if control.disabled() {
                VisualState {
                    border_edges,
                    border_mask,
                    ..VisualState::default()
                }
            } else {
                VisualState {
                    border_edges,
                    border_mask,
                    hovered: self.hover == Some(index),
                    focused: settings.focus_visible
                        && self.focus_visible
                        && self.focus == Some(index),
                    press: self.transitions[index].value_at(self.now, PRESS.easing),
                    pointer: if self.hover == Some(index) {
                        self.cursor
                    } else {
                        None
                    },
                }
            };
            self.controls.record(index).paint.draw(
                control,
                bounds,
                padding,
                state,
                out,
                &self.paint_stats,
            );
            (
                control.painted_child_offset(bounds, state),
                control.scroll_input(),
            )
        };
        if self.ui_scale != 1.0 {
            out.push(Command::PushScale {
                scale: self.ui_scale,
            });
        }
        out.push(Command::PushClip(self.viewport));
        self.root.paint_frame(self.viewport, out, &paint_control);
        if let Some((anchor, text, since)) = &self.hint
            && self.now.saturating_sub(*since) >= settings.tooltip_delay
        {
            let width = (text.chars().map(crate::Label::estimate).sum::<f32>() * 14.0 + 24.)
                .min(320.)
                .min(self.viewport.width);
            let height = 32.0_f32.min(self.viewport.height);
            let x = (anchor.x + (anchor.width - width) * 0.5).clamp(
                self.viewport.x,
                self.viewport.x + (self.viewport.width - width).max(0.),
            );
            let y = if anchor.y >= self.viewport.y + height + 6. {
                anchor.y - height - 6.
            } else {
                (anchor.y + anchor.height + 6.).min(self.viewport.y + self.viewport.height - height)
            };
            out.push(Command::Rect {
                x,
                y,
                width,
                height,
                color: 0xff151516,
            });
            crate::Label::paint_text(
                out,
                text,
                Bounds {
                    x: x + 6.,
                    y,
                    width: width - 12.,
                    height,
                },
                14.,
                0xfff4f4f1,
                true,
            );
        }
        out.push(Command::PopClip);
        if self.ui_scale != 1.0 {
            out.push(Command::PopTransform);
        }
    }
    /** 用单调递增的毫秒时刻更新场景，忽略倒退的采样。 */
    pub fn set_time(&mut self, ms: u64) {
        if !self.suspended {
            self.now = self.now.max(ms);
        }
    }

    /** 当前场景的单调毫秒时刻，供宿主计时和输入共享。 */
    pub fn time_ms(&self) -> u64 {
        self.now
    }

    /** 推进布局、手势和动画并合并下次唤醒时间。宿主可通过 frame_delay 查询延迟。 */
    pub fn tick(&mut self, ms: u64) -> bool {
        if self.suspended {
            return false;
        }
        self.set_time(ms);
        self.sync_nodes();
        self.measure_if_needed();
        self.cancel_disabled();
        let click_delay = self.advance_pending_click();
        let long_delay = self.advance_long_press();
        let repeat_delay = self
            .advance_repeat()
            .into_iter()
            .chain(self.advance_touch_hold())
            .chain(click_delay)
            .chain(long_delay)
            .min();
        let settings = self.resources.settings.get();
        let visible_press = self.advance_presses(settings);
        let animation_delay =
            self.animations
                .advance(self.now, &mut self.controls, &self.placements);
        /* 滚动动画改变子视口位置，在本帧绘制前同步布局。 */
        self.measure_if_needed();
        let caret = self
            .focus
            .filter(|&index| !self.placements[index].visible.is_empty())
            .and_then(|index| self.controls.get_mut(index).advance_caret(self.now));
        self.frame_delay = if !visible_press && !self.motion_visible {
            animation_delay
                .into_iter()
                .chain(caret)
                .chain(repeat_delay)
                .min()
        } else {
            Some(0)
        };
        let held = self.touch_input
            && self.gesture.as_ref().is_some_and(|g| {
                g.repeated
                    && !g.scrolling
                    && !g.index.is_some_and(|i| {
                        self.controls.get(i).repeat_on_hold() || self.has_long_press(i)
                    })
            });
        let hint = if held && self.active_modal.is_none() {
            self.root.tooltip_at(self.cursor, None, self.viewport)
        } else if self.gesture.is_none() && self.active_modal.is_none() {
            let focus = self.focus.filter(|_| self.focus_visible);
            let cursor = self.cursor.filter(|_| !self.touch_input && focus.is_none());
            self.root.tooltip_at(cursor, focus, self.viewport)
        } else {
            None
        };
        let changed = match (&self.hint, &hint) {
            (Some((a, t, _)), Some((b, u))) => a != b || t != u,
            (None, None) => false,
            _ => true,
        };
        if changed {
            let since = if held {
                self.gesture.as_ref().map_or(self.now, |g| g.started_at)
            } else {
                self.now
            };
            self.hint = hint.map(|(b, t)| (b, t, since));
        }
        if let Some((_, _, since)) = &self.hint {
            let delay = settings
                .tooltip_delay
                .saturating_sub(self.now.saturating_sub(*since));
            if delay > 0 {
                self.frame_delay = Some(self.frame_delay.map_or(delay, |wait| wait.min(delay)));
            }
        }
        changed || self.frame_delay.is_some()
    }

    /** 返回最近一次推进动画后剩余的等待毫秒数。零表示下一帧。 */
    pub fn frame_delay(&self) -> Option<u64> {
        self.frame_delay
    }

    /** 仅调度有可见反馈的帧。不可见控件仍按同一时钟结算进度。 */
    pub(super) fn advance_presses(&mut self, settings: crate::InteractionSettings) -> bool {
        let mut visible = false;
        self.active_transitions.retain(|&index| {
            let active = self.transitions[index].advance(None, PRESS, self.now, settings);
            visible |= active && !self.placements[index].visible.is_empty();
            active
        });
        visible
    }

    /** 指针和键盘使用一致的过渡，单个控件只登记一次待更新任务。 */
    pub(super) fn press_to(&mut self, index: usize, target: f32) {
        if self.transitions[index].advance(
            Some(target),
            PRESS,
            self.now,
            self.resources.settings.peek(),
        ) && !self.active_transitions.contains(&index)
        {
            self.active_transitions.push(index);
        }
    }
}
