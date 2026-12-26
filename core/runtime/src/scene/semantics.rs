/*! 按已完成的布局生成辅助功能树，按路径查询和执行语义操作。 */

use super::{Scene, SemanticNode};
use crate::{Bounds, InputSource, Key, SemanticRole};

impl Scene {
    /** 按 ID 路径查询当前布局边界，DSL 的匿名根节点可省略。 */
    pub fn bounds_for(&self, path: &[&str]) -> Option<Bounds> {
        self.root.lookup(path)
    }

    /** 按标签查询所有可见声明的逻辑边界。标签可重复，也不参与身份匹配。 */
    pub fn bounds_by_tag(&self, tag: &str) -> Vec<Bounds> {
        let mut matches = Vec::new();
        self.root.tagged_bounds(tag, &[], &mut matches);
        matches
    }

    /** 从具名测试区域查找底层控件的子节点。 */
    pub fn bounds_in_tag(&self, tag: &str, path: &[&str]) -> Option<Bounds> {
        let mut matches = Vec::new();
        self.root.tagged_bounds(tag, path, &mut matches);
        matches.first().copied()
    }

    /** 先应用待处理的布局变化，再校验语义路径是否仍可交互。 */
    fn semantic_target(&mut self, path: &[String]) -> Option<usize> {
        if self.suspended {
            return None;
        }
        self.sync_nodes();
        self.measure_if_needed();
        let index = self.root.control_at_path(path)?;
        if !self.input_enabled(index) || self.placements[index].visible.is_empty() {
            return None;
        }
        Some(index)
    }

    /** 通过当前语义路径聚焦编辑器或执行一次辅助激活，返回是否接受。 */
    pub fn activate_semantic(&mut self, path: &[String]) -> bool {
        let Some(index) = self.semantic_target(path) else {
            return false;
        };
        if self.can_focus(index) {
            self.set_focus(Some(index), true);
        }
        if self.controls.get(index).accepts_text() {
            self.reveal(index);
            return true;
        }
        if !self.controls.get(index).keyboard_pressable() {
            return false;
        }
        self.activate_key(index, InputSource::Accessibility);
        true
    }

    /** 沿指定方向调节可操作的滑块或滚动视口。 */
    pub fn adjust_semantic(&mut self, path: &[String], forward: bool) -> bool {
        let Some(index) = self.semantic_target(path) else {
            return false;
        };
        let control = self.controls.get_mut(index);
        match control.semantic_role() {
            Some(SemanticRole::ScrollView) => {
                control.handle_key(if forward { Key::Down } else { Key::Up })
            }
            Some(SemanticRole::Slider) => {
                let keys = if forward {
                    [Key::Right, Key::Up]
                } else {
                    [Key::Left, Key::Down]
                };
                if !keys
                    .into_iter()
                    .any(|key| control.adjust(key, InputSource::Accessibility))
                {
                    return false;
                }
                self.sound
                    .request(self.placements[index].feedback(control.adjustment_sound()));
                self.animations.schedule(index);
                true
            }
            _ => false,
        }
    }

    /** 仅在系统请求辅助信息时生成快照，避免每帧复制名称和路径。 */
    pub fn semantics(&self) -> Vec<SemanticNode> {
        let mut result = Vec::new();
        self.root.visit_semantics(
            &mut Vec::new(),
            &mut Vec::new(),
            &mut |path, index, test_tag, tags, bounds, explicit, description| {
                if index.is_some_and(|id| self.input_blocked(id))
                    || (index.is_none() && self.active_modal.is_some())
                {
                    return;
                }
                let visible = index.map_or_else(
                    || bounds.intersect(self.viewport),
                    |id| self.placements[id].visible,
                );
                if visible.is_empty() {
                    return;
                }
                let control = index.map(|id| self.controls.get(id));
                let role = control.and_then(|control| control.semantic_role());
                let label = explicit
                    .map(|value| value.get())
                    .or_else(|| control.and_then(|control| control.accessibility_label()));
                if role.is_none() && label.is_none() && description.is_none() {
                    return;
                }
                result.push(SemanticNode {
                    path: path.to_vec(),
                    test_tag: test_tag.map(str::to_owned),
                    tags: tags.to_vec(),
                    role: role.unwrap_or(SemanticRole::Group),
                    label: label.unwrap_or_default(),
                    description: description.map(|text| text.get()),
                    checked: control.and_then(|control| control.accessibility_checked()),
                    bounds: Bounds {
                        x: visible.x * self.ui_scale,
                        y: visible.y * self.ui_scale,
                        width: visible.width * self.ui_scale,
                        height: visible.height * self.ui_scale,
                    },
                    focused: index.is_some() && index == self.focus,
                    disabled: index.is_some_and(|id| !self.input_enabled(id)),
                });
            },
        );
        result
    }
}
