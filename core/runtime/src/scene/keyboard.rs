/*! 向当前焦点和顶层浮层分发按键、文字与输入法动作。 */

use super::{Scene, Tween};
use crate::{ActivationKind, InputSource, Key};

impl Scene {
    /** 将按键优先交给有效的编辑器或浮层，再尝试焦点导航。 */
    pub fn key(&mut self, key: Key) -> bool {
        if self.suspended {
            return false;
        }
        self.sync_nodes();
        self.measure_if_needed();
        let changed = self.cancel_disabled();
        let handled = self.dispatch_key(key) || self.move_focus(key);
        self.update_floating_presence();
        self.cancel_disabled() || handled || changed
    }

    /** 判断当前焦点是否需要宿主建立文字输入连接。 */
    pub fn accepts_text(&self) -> bool {
        !self.suspended
            && self.focus.is_some_and(|index| {
                self.controls.get(index).accepts_text() && self.input_enabled(index)
            })
    }

    /** 焦点接受输入并允许换行时返回 true。 */
    pub fn text_multiline(&self) -> bool {
        self.accepts_text()
            && self
                .focus
                .is_some_and(|index| self.controls.get(index).text_multiline())
    }

    /** 更换焦点、挂起或切换数据源时，使之前的输入连接失效。 */
    pub(super) fn renew_input_session(&self) {
        self.focus_epoch.set(self.focus_epoch.get().wrapping_add(1));
    }

    /** 消费已到达的声明变化后查询输入连接，供平台在执行延迟返回的操作前核对。 */
    pub fn sync_text_state(&mut self) -> Option<crate::TextInputState> {
        if self.suspended {
            return None;
        }
        self.sync_nodes();
        self.measure_if_needed();
        self.cancel_disabled();
        self.text_state()
    }

    /** 查询当前编辑器的可见文字与候选窗位置，不向系统泄露密码。 */
    pub fn text_state(&self) -> Option<crate::TextInputState> {
        if !self.accepts_text() {
            return None;
        }
        let mut state = self.controls.get(self.focus?).text_state()?;
        if self.editor_revision.replace(state.session) != state.session {
            self.renew_input_session();
        }
        state.session = self.focus_epoch.get();
        if let Some(bounds) = state.caret_bounds.as_mut() {
            bounds.x *= self.ui_scale;
            bounds.y *= self.ui_scale;
            bounds.width *= self.ui_scale;
            bounds.height *= self.ui_scale;
        }
        Some(state)
    }

    /** 在 UI 线程执行一次显式的剪贴板操作。系统调用期间焦点或绑定变化会取消后续修改。 */
    pub fn clipboard(
        &mut self,
        action: crate::ClipboardAction,
        service: &mut dyn crate::Clipboard,
    ) -> bool {
        use crate::{ClipboardAction, EditCommand};
        let Some(state) = self.sync_text_state() else {
            return false;
        };
        match action {
            ClipboardAction::Copy | ClipboardAction::Cut => {
                let Some(text) = state.selected_text() else {
                    return false;
                };
                if !service.write_text(text) {
                    return false;
                }
                if action == ClipboardAction::Copy {
                    return true;
                }
                self.sync_text_state().as_ref() == Some(&state)
                    && self.edit_text(EditCommand::DeleteSelection)
            }
            ClipboardAction::Paste => {
                let Some(text) = service.read_text().filter(|s| !s.is_empty()) else {
                    return false;
                };
                self.sync_text_state().as_ref() == Some(&state) && self.input_text(&text)
            }
        }
    }

    /** 平台输入法与快捷键共用当前焦点及模态边界。 */
    pub fn edit_text(&mut self, command: crate::EditCommand<'_>) -> bool {
        if self.suspended {
            return false;
        }
        self.sync_nodes();
        self.measure_if_needed();
        self.cancel_disabled();
        if !self.accepts_text() {
            return false;
        }
        let Some(index) = self.focus else {
            return false;
        };
        let submit = matches!(command, crate::EditCommand::Submit);
        if submit && self.text_multiline() {
            return false;
        }
        let handled = self.controls.get_mut(index).edit_text(command);
        if submit && handled {
            self.set_focus(None, false);
            self.submitted_editor = self.active_modal.map(|_| index);
            self.update_floating_presence();
        }
        handled
    }

    /** 向当前可编辑的焦点控件提交文字，返回实际处理结果。 */
    pub fn input_text(&mut self, text: &str) -> bool {
        if self.suspended {
            return false;
        }
        self.sync_nodes();
        self.measure_if_needed();
        self.cancel_disabled();
        if !self.accepts_text() {
            return false;
        }
        self.focus
            .is_some_and(|index| self.controls.get_mut(index).input_text(text))
    }

    /** 让键盘和辅助功能共用激活、声音和按压反馈。 */
    pub(super) fn activate_key(&mut self, index: usize, source: InputSource) {
        let sound = self.controls.get_mut(index).activate_from(source);
        self.notify_activation(index, source, ActivationKind::Activate);
        self.sound.request(self.placements[index].feedback(sound));
        self.transitions[index] = Tween::initial(1., self.now);
        self.press_to(index, 0.);
        self.animations.schedule(index);
    }

    /** 协调输入法、当前控件和浮层的按键消费顺序。 */
    fn dispatch_key(&mut self, key: Key) -> bool {
        /* 输入法优先消费返回键，第二次返回才关闭弹窗。 */
        if key == Key::Escape
            && self.accepts_text()
            && self.focus.is_some_and(|index| {
                self.controls
                    .get_mut(index)
                    .edit_text(crate::EditCommand::CancelPreedit)
            })
        {
            return true;
        }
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
                if !self.focus.is_some_and(|i| self.placements[i].muted) {
                    self.sound.request(sound);
                }
                if handled {
                    return true;
                }
            }
        }
        if self
            .focus
            .is_some_and(|index| self.controls.get_mut(index).handle_key(key))
        {
            return true;
        }
        if key == Key::Escape && !self.accepts_text() {
            /* 从前景到背景逐个询问，返回 false 的普通容器把机会留给祖先。 */
            for &index in self.control_order.iter().rev() {
                if !self.placements[index].visible.is_empty()
                    && self.input_enabled(index)
                    && self.controls.get(index).has_escape_handler()
                    && (self.controls.get_mut(index).escape() || self.active_modal.is_some())
                {
                    return true;
                }
            }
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
                        /* 先确认目标可以滚入视野，跳过被固定容器彻底裁掉的控件。 */
                        changed |= self.reveal(index);
                        if self.placements[index].visible.is_empty() {
                            continue;
                        }
                        self.set_focus(Some(index), true);
                        /* 失焦会关闭旧控件的列表，按最新布局调整新焦点。 */
                        self.measure_if_needed();
                        self.reveal_focus();
                        return true;
                    }
                }
                changed
            }
            Key::Escape => {
                /* 拒绝关闭的模态层也要隔离宿主返回，不能继续弹出背景页面。 */
                if self.active_modal.is_some() {
                    return true;
                }
                if !self.accepts_text()
                    && self.root.pop_page(&|index| {
                        let page = self.placements[index];
                        /* 无内容的页面高度可为零。隐藏、折叠及被裁掉的正常页面不能拦截返回。 */
                        self.input_enabled(index)
                            && page.visible.width > 0.
                            && (page.visible.height > 0. || page.bounds.height == 0.)
                    })
                {
                    return true;
                }
                let changed = self.pending_click.take().is_some() | self.cancel();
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
                    self.activate_key(i, InputSource::Keyboard);
                    true
                } else {
                    /* 与指针提交保持相同顺序，在回调改动控件状态前取得音效。 */
                    let control = self.controls.get_mut(i);
                    let cue = control.adjustment_sound();
                    if !control.adjust(key, InputSource::Keyboard) {
                        return false;
                    }
                    self.sound.request(self.placements[i].feedback(cue));
                    self.animations.schedule(i);
                    true
                }
            }
        }
    }
}
