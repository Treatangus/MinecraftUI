//! 标题、说明与一组设置项共用的内容区域。

use std::rc::Rc;

use minecraftui_core::{Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect};

use crate::minecraft_app::ShellSlot;
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{MinecraftDivider, MinecraftText};

#[derive(Default)]
pub struct MinecraftSection {
    title: Option<Binding<String>>,
    description: Option<Binding<String>>,
    content: Option<ShellSlot>,
    gap: f32,
}

impl MinecraftSection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, text: impl Into<Binding<String>>) -> Self {
        self.title = Some(text.into());
        self
    }

    pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }
}

impl Component for MinecraftSection {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let inherited = cx.inherited::<MinecraftTheme>();
        let theme = inherited.as_deref().unwrap_or(&ORE_COLORS);
        let mut headings = Vec::new();
        if let Some(title) = &self.title {
            headings.push(Node::component(
                "title",
                Layout::default(),
                MinecraftText::new(title.clone()).font_size(20.0).wrap(true),
            ));
        }
        if let Some(description) = &self.description {
            headings.push(Node::component(
                "description",
                Layout::default(),
                MinecraftText::new(description.clone())
                    .color(theme.text_secondary)
                    .font_size(15.0)
                    .wrap(true),
            ));
        }
        let mut children = Vec::new();
        if !headings.is_empty() {
            let header = Layout {
                padding: Some(Insets::new(16.0, 16.0, 16.0, 10.0)),
                ..Layout::default()
            };
            children.push(Node::column("header", header, 2.0, headings));
            children.push(
                MinecraftDivider::new()
                    .color(theme.divider_light)
                    .into_node("line", Layout::default()),
            );
        }
        if let Some(content) = &self.content {
            children.push(Node::column(
                "content",
                Layout::default(),
                self.gap,
                content(),
            ));
        }
        Element::new(Rect::new(0.0).with_fill(theme.background)).with_children(0.0, children)
    }
}
