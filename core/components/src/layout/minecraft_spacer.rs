/*! 透明的声明式间距控件。 */

use std::rc::Rc;

use minecraftui_runtime::{Component, ComponentContext, Element, Node, Rect};

/** 在水平容器中占用未被固定宽度子节点分配的空间。 */
#[derive(Clone, Default)]
pub struct MinecraftSpacer {
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftSpacer {
    /** 创建不绘制、也不拦截输入的空白区域。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 向空白区域中声明可选子控件。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置多个子节点之间的纵向间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl Component for MinecraftSpacer {
    /** 将留白的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        Element::new(Rect::new(0.0)).with_children(self.gap, children)
    }
}
