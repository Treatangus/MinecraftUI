/*! 卡片正文的行高、内边距与子内容布局。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect,
};

use crate::minecraft_card::CardLabel;

/** 段落正文，可直接绑定文本或声明自定义子内容。 */
#[derive(Clone)]
pub struct MinecraftCardText {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 文本测量与绘制共用的逻辑字号。 */
    size: f32,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 是否使用起始侧排版。 */
    leading: bool,
}

impl Default for MinecraftCardText {
    /** 返回卡片正文的默认配置。 */
    fn default() -> Self {
        Self {
            text: "".into(),
            size: 15.0,
            content: None,
            leading: false,
        }
    }
}

impl MinecraftCardText {
    /** 创建空白卡片正文。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置固定或响应式正文。换行符分隔显示行。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 指定正文字号。 */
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

    /** 正文是卡片的首个区域时，保留顶部内边距。 */
    pub fn leading(mut self, leading: bool) -> Self {
        self.leading = leading;
        self
    }
}

impl Component for MinecraftCardText {
    /** 将卡片正文的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let padding = Insets::new(16.0, if self.leading { 16.0 } else { 0.0 }, 16.0, 16.0);
        if let Some(content) = &self.content {
            let column = Node::column(
                "paragraph",
                Layout {
                    padding: Some(padding),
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
            color: 0xffffffff,
            line_factor: 1.45,
            padding,
        })
    }
}
