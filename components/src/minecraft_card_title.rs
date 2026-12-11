//! 卡片的标题文案和标题内容区。

use std::rc::Rc;

use minecraftui_core::{Binding, Component, ComponentContext, Element, Insets, Node, Rect};

use crate::minecraft_card::{CardLabel, Slot};

/// 卡片的主标题，默认字号为 18 逻辑像素。
#[derive(Clone)]
pub struct MinecraftCardTitle {
    text: Binding<String>,
    size: f32,
    content: Option<Slot>,
}

impl Default for MinecraftCardTitle {
    fn default() -> Self {
        Self {
            text: "".into(),
            size: 18.0,
            content: None,
        }
    }
}

impl MinecraftCardTitle {
    /// 创建空白标题。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置固定或响应式标题文案。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /// 指定标题字号。
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    /// 使用声明式子内容替代默认文案。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }
}

impl Component for MinecraftCardTitle {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        if let Some(content) = &self.content {
            return Element::new(Rect::new(0.0)).with_children(0.0, content());
        }
        Element::new(CardLabel {
            text: self.text.clone(),
            size: self.size,
            color: 0xffffffff,
            line_factor: 1.2,
            padding: Insets::default(),
        })
    }
}
