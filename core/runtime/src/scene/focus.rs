/*! 按可见顺序分配焦点，处理模态恢复及将目标滚入视野。 */

use super::Scene;
use crate::Key;

impl Scene {
    /** 切换模态范围时暂存背景焦点，退出后优先恢复仍可用的触发者。 */
    pub(super) fn update_modal_focus(&mut self) {
        if let Some(index) = self.focus
            && self.input_blocked(index)
        {
            /* 遮罩打开时记住之前的焦点，暂时将键盘交给最上层。 */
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
        if self
            .submitted_editor
            .is_some_and(|index| self.input_blocked(index) || self.active_modal.is_none())
        {
            self.submitted_editor = None;
        }
        if self.focus.is_none() && self.active_modal.is_some() && self.submitted_editor.is_none() {
            self.focus_modal();
        }
    }

    /** 为当前模态层选取可以获得焦点的控件。 */
    fn focus_modal(&mut self) {
        let first = self.control_order.iter().copied().find(|&candidate| {
            !self.placements[candidate].visible.is_empty() && self.can_focus(candidate)
        });
        self.set_focus(first, self.focus_visible);
    }

    /** 切换焦点并使旧输入连接失效，同时通知获得和失去焦点的控件。 */
    pub(super) fn set_focus(&mut self, index: Option<usize>, visible: bool) {
        if self.focus != index {
            self.submitted_editor = None;
            if let Some(previous) = self.focus {
                self.controls.get_mut(previous).focus_changed(false);
            }
            if let Some(next) = index {
                self.controls.get_mut(next).focus_changed(true);
            }
            self.focus = index;
            self.renew_input_session();
        }
        self.focus_visible = visible && index.is_some();
    }

    /** 调整滚动以尽量显示当前焦点。 */
    pub(super) fn reveal_focus(&mut self) {
        if let Some(index) = self.focus {
            self.reveal(index);
        }
    }

    /** 逐层调整祖先视口，使目标可见并报告位置是否改变。 */
    pub(super) fn reveal(&mut self, index: usize) -> bool {
        let mut bounds = self.placements[index].focus_bounds;
        let mut parent = self.placements[index].scroll_ancestor;
        let mut changed = false;
        /* 先调整最近的滚动容器，再将当前可见的目标区域交给外层容器。 */
        while let Some(scroller) = parent {
            let placement = self.placements[scroller];
            if let Some(viewport) = placement.scroll_viewport {
                let previous = self.placements[index].bounds;
                if self
                    .controls
                    .get_mut(scroller)
                    .scroll_to_reveal(viewport, bounds)
                {
                    self.arrange();
                    bounds.y += self.placements[index].bounds.y - previous.y;
                    bounds.x += self.placements[index].bounds.x - previous.x;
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

    /** 编辑、调值和弹层先处理按键，剩下的方向输入在同一模态层内寻找邻居。 */
    pub(super) fn move_focus(&mut self, key: Key) -> bool {
        if !matches!(key, Key::Left | Key::Right | Key::Up | Key::Down) || self.accepts_text() {
            return false;
        }
        let from = self.focus.map(|id| self.placements[id]);
        let horizontal = matches!(key, Key::Left | Key::Right);
        let reverse = matches!(key, Key::Left | Key::Up);
        let mut best = None;
        let mut best_score = f32::INFINITY;
        for &candidate in &self.control_order {
            let item = self.placements[candidate];
            if Some(candidate) == self.focus
                || item.scroll_viewport.is_some()
                || !self.can_focus(candidate)
            {
                continue;
            }
            let Some(origin) = from else {
                if !item.visible.is_empty() {
                    best = Some(candidate);
                    break;
                }
                continue;
            };
            let same_pane = item.scroll_ancestor == origin.scroll_ancestor;
            if item.visible.is_empty() && !same_pane {
                continue;
            }
            let a = origin.bounds;
            let b = item.bounds;
            let dx = b.x - a.x + (b.width - a.width) * 0.5;
            let dy = b.y - a.y + (b.height - a.height) * 0.5;
            let (along, across, span) = if horizontal {
                (dx, dy, (a.height + b.height) * 0.5)
            } else {
                (dy, dx, (a.width + b.width) * 0.5)
            };
            if along.abs() < 0.5 || (along < 0.0) != reverse {
                continue;
            }
            /* 优先同一行或列。侧栏上下移动不跳到正文，左右可直接切换区域。 */
            let cross_gap = (across.abs() - span).max(0.0);
            let score = along.abs()
                + 0.4 * across.abs()
                + 4.0 * cross_gap
                + if !horizontal && !same_pane {
                    self.viewport.height
                } else {
                    0.0
                };
            if score < best_score {
                best = Some(candidate);
                best_score = score;
            }
        }
        let Some(index) = best else { return false };
        self.reveal(index);
        if self.placements[index].visible.is_empty() {
            return false;
        }
        self.set_focus(Some(index), true);
        self.measure_if_needed();
        self.reveal_focus();
        true
    }
}
