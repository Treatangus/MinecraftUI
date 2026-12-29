/*! 按参考内边距横向排列独立的卡片操作控件。 */

use std::rc::Rc;

use minecraftui_runtime::{Component, ComponentContext, Element, Insets, Layout, Node, Rect};

/** 通常用于静态卡片底部的操作区。 */
#[derive(Clone, Default)]
pub struct MinecraftCardActions {
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 是否从操作区的起始侧排列。 */
    leading: bool,
}

impl MinecraftCardActions {
    /** 创建空操作区。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 声明水平排列的操作控件。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 操作区是卡片的首个区域时，保留顶部内边距。 */
    pub fn leading(mut self, leading: bool) -> Self {
        self.leading = leading;
        self
    }
}

impl Component for MinecraftCardActions {
    /** 将卡片操作区的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        let row = Node::row(
            "actions",
            Layout {
                min_height: Some(50.0),
                padding: Some(Insets::new(
                    16.0,
                    if self.leading { 16.0 } else { 0.0 },
                    16.0,
                    16.0,
                )),
                ..Layout::default()
            },
            8.0,
            children,
        );
        Element::new(Rect::new(0.0)).with_children(0.0, vec![row])
    }
}
