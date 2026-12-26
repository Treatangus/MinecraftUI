/*! 遍历已摆放的控件，查询命中路径、语义节点和提示文字。 */

use super::{LayerQueue, MountedNode};
use crate::{Binding, Bounds, HitTest};

impl MountedNode {
    /** 按场景顺序访问控件，浮层与主体按各自次序遍历。 */
    pub(crate) fn visit_controls(&self, visit: &mut impl FnMut(usize, &crate::NodeOptions)) {
        let mut layers = LayerQueue::new();
        self.visit_main_controls(visit, &mut layers);
        while let Some(layer) = layers.next() {
            layer.visit_main_controls(visit, &mut layers);
        }
    }

    /** 访问普通子树并将弹出内容加入同一层级队列。 */
    fn visit_main_controls<'a>(
        &'a self,
        visit: &mut impl FnMut(usize, &crate::NodeOptions),
        layers: &mut LayerQueue<&'a Self>,
    ) {
        if let Some(index) = self.content.index() {
            visit(index, &self.options);
        }
        let (main, layer) = self.split_layers();
        if let (Some(layer), Some(spec)) = (layer, &self.floating) {
            layers.push(layer, spec.scrim.is_some(), spec.order);
        }
        for child in main {
            child.visit_main_controls(visit, layers);
        }
    }

    /** 按测试标签收集匹配区域，允许同名标签出现多次。 */
    pub(crate) fn tagged_bounds(&self, tag: &str, path: &[&str], results: &mut Vec<Bounds>) {
        if self.options.visibility() != crate::Visibility::Visible
            || self
                .options
                .motion
                .as_ref()
                .is_some_and(|motion| motion.collapsed())
        {
            return;
        }
        if self.options.test_tag.as_deref() == Some(tag) {
            if path.is_empty() {
                results.push(self.bounds);
            } else if let Some(bounds) = self.lookup_children(path) {
                results.push(bounds);
            }
        }
        for child in &self.children {
            child.tagged_bounds(tag, path, results);
        }
    }

    /** 导航压栈前记录焦点路径，避免把已经释放的控件编号带到下一次挂载。 */
    pub(crate) fn control_path(&self, index: usize, path: &mut Vec<String>) -> bool {
        path.push(self.id.clone());
        if self.content.index() == Some(index)
            || self
                .children
                .iter()
                .any(|child| child.control_path(index, path))
        {
            return true;
        }
        path.pop();
        false
    }

    /** 优先让最深、最靠前的可交互页面处理返回，空的根栈交给父级。 */
    pub(crate) fn pop_page(&self, enabled: &impl Fn(usize) -> bool) -> bool {
        if self
            .children
            .iter()
            .rev()
            .any(|child| child.pop_page(enabled))
        {
            return true;
        }
        if let super::MountedContent::Component(scope) = &self.content
            && let Some(page) = (scope.component.as_ref() as &dyn std::any::Any)
                .downcast_ref::<crate::navigation::PageHost>()
            && enabled(scope.index)
        {
            return (page.back)();
        }
        false
    }

    /** 从当前挂载树按完整路径定位控件编号。 */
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

    /** 按实际挂载顺序生成辅助功能所需的逻辑路径和区域。 */
    pub(crate) fn visit_semantics(
        &self,
        path: &mut Vec<String>,
        tags: &mut Vec<String>,
        visit: &mut impl FnMut(
            &[String],
            Option<usize>,
            Option<&str>,
            &[String],
            Bounds,
            Option<&Binding<String>>,
            Option<&Binding<String>>,
        ),
    ) {
        if self.options.visibility() != crate::Visibility::Visible {
            return;
        }
        if self.options.decorative {
            return;
        }
        if let Some(tag) = &self.options.test_tag {
            tags.push(tag.clone());
        }
        path.push(self.id.clone());
        if self.accessibility_label.is_some()
            || self.options.description.is_some()
            || self.content.index().is_some()
        {
            visit(
                path,
                self.content.index(),
                self.options.test_tag.as_deref(),
                tags,
                self.bounds,
                self.accessibility_label.as_ref(),
                self.options.description.as_ref(),
            );
        }
        for child in &self.children {
            child.visit_semantics(path, tags, visit);
        }
        if self.options.test_tag.is_some() {
            tags.pop();
        }
        path.pop();
    }

    /** 沿局部标识组成的路径查询当前摆放范围。 */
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

    /** 查找给定坐标下可展示提示信息的节点。 */
    pub(crate) fn tooltip_at(
        &self,
        cursor: Option<(f32, f32)>,
        focus: Option<usize>,
        clip: Bounds,
    ) -> Option<(Bounds, String)> {
        if self.options.visibility() != crate::Visibility::Visible {
            return None;
        }
        let visible = self.bounds.intersect(clip);
        let cursor = cursor.filter(|_| self.options.hit_test != HitTest::Ignore);
        let inside = cursor.is_some_and(|(x, y)| visible.contains(x, y));
        if !inside
            && focus.is_none()
            && !self.contains_floating_layers
            && !cursor.is_some_and(|(x, y)| self.content_clip.contains(x, y))
        {
            return None;
        }
        let (main, popup) = self.split_layers();
        if let Some(tip) = popup.and_then(|child| child.tooltip_at(cursor, focus, clip)) {
            return Some(tip);
        }
        for child in main.iter().rev() {
            if let Some(tip) = child.tooltip_at(cursor, focus, self.content_clip) {
                return Some(tip);
            }
        }
        if !visible.is_empty() && (inside || (focus.is_some() && self.content.index() == focus)) {
            let text = self.options.tooltip.as_ref()?.get();
            if !text.trim().is_empty() {
                return Some((visible, text));
            }
        }
        None
    }

    /** 在直接子项中匹配下一段局部路径。 */
    fn lookup_children(&self, path: &[&str]) -> Option<Bounds> {
        self.children.iter().find_map(|child| child.lookup(path))
    }
}
