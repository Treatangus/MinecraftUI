/*! 使用弱强调颜色和顶部留白的卡片副标题。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect,
};

use crate::minecraft_card::CardLabel;

/** 副标题与相邻内容之间的距离。 */
const SPACING: Insets = Insets {
    left: 0.0,
    top: 4.0,
    right: 0.0,
    bottom: 0.0,
};

/** 卡片的副标题，默认字号为 13 逻辑像素。 */
#[derive(Clone)]
pub struct MinecraftCardSubtitle {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 控件的逻辑尺寸。 */
    size: f32,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
}

impl Default for MinecraftCardSubtitle {
    /** 返回卡片副标题的默认配置。 */
    fn default() -> Self {
        Self {
            text: "".into(),
            size: 13.0,
            content: None,
        }
    }
}

impl MinecraftCardSubtitle {
    /** 创建空白副标题。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置固定或响应式副标题文案。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 指定副标题字号。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    /** 使用声明式子内容替代默认文案。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }
}

impl Component for MinecraftCardSubtitle {
    /** 将卡片副标题的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        if let Some(content) = &self.content {
            let column = Node::column(
                "subtitle",
                Layout {
                    padding: Some(SPACING),
                    ..Layout::default()
                },
                0.0,
                content(),
            );
            return Element::new(Rect::new(0.0)).with_children(0.0, vec![column]);
        }
        Element::new(CardLabel {
            text: self.text.clone(),
            size: self.size,
            color: 0xdbd0d1d4,
            line_factor: 1.35,
            padding: SPACING,
        })
    }
}
