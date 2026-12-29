/*! 组合卡片项的前置区、主内容和尾部区。 */

use std::rc::Rc;

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

use crate::{
    minecraft_card_subtitle::MinecraftCardSubtitle, minecraft_card_title::MinecraftCardTitle,
};

/** 卡片的三列内容区域，中间列使用剩余宽度。 */
#[derive(Clone, Default)]
pub struct MinecraftCardItem {
    /** 主内容之前的区域。 */
    prepend: Option<crate::NodeContent>,
    /** 标题文案。 */
    title: Option<MinecraftCardTitle>,
    /** 主标题下方的辅助内容。 */
    subtitle: Option<MinecraftCardSubtitle>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 主内容之后的区域。 */
    append: Option<crate::NodeContent>,
    /** 起始侧内容的预留宽度。 */
    prepend_width: Option<f32>,
    /** 末尾侧内容的预留宽度。 */
    append_width: Option<f32>,
}

impl MinecraftCardItem {
    /** 创建空卡片项。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 向最左侧放置图标或其他内容，默认宽 32 逻辑像素。 */
    pub fn leading_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.prepend = Some(Rc::new(compose));
        self
    }

    /** 指定最左侧内容的布局宽度。 */
    pub fn prepend_width(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.prepend_width = Some(width);
        }
        self
    }

    /** 按标题样式组织中间列的标题内容。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title = Some(MinecraftCardTitle::new().content(compose));
        self
    }

    /** 显示使用默认样式的标题文案。 */
    pub fn title_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.title = Some(MinecraftCardTitle::new().text(text));
        self
    }

    /** 按副标题样式组织中间列的副标题内容。 */
    pub fn supporting_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.subtitle = Some(MinecraftCardSubtitle::new().content(compose));
        self
    }

    /** 显示使用默认样式的副标题文案。 */
    pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
        self.subtitle = Some(MinecraftCardSubtitle::new().text(text));
        self
    }

    /** 在标题和副标题之后排列额外内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 向最右侧放置角标或其他内容，默认宽 64 逻辑像素。 */
    pub fn trailing_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.append = Some(Rc::new(compose));
        self
    }

    /** 指定最右侧内容的布局宽度。 */
    pub fn append_width(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.append_width = Some(width);
        }
        self
    }

    /** 判断卡片条目中是否存在主内容。 */
    pub(crate) fn has_content(&self) -> bool {
        self.prepend.is_some()
            || self.title.is_some()
            || self.subtitle.is_some()
            || self.content.is_some()
            || self.append.is_some()
    }

    /** 生成主标题、辅助文字或自定义中心区域。 */
    fn center(&self) -> Node {
        let mut children = Vec::new();
        if let Some(title) = &self.title {
            children.push(Node::component(
                "_card_title",
                Layout::default(),
                title.clone(),
            ));
        }
        if let Some(subtitle) = &self.subtitle {
            children.push(Node::component(
                "_card_subtitle",
                Layout::default(),
                subtitle.clone(),
            ));
        }
        if let Some(content) = &self.content {
            children.extend(content());
        }
        Node::column("main", Layout::default(), 0.0, children)
    }
}

impl Component for MinecraftCardItem {
    /** 将卡片条目的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut columns = Vec::with_capacity(3);
        if let Some(prepend) = &self.prepend {
            columns.push(side(
                "prepend",
                self.prepend_width.unwrap_or(32.0),
                prepend(),
            ));
        }
        columns.push(self.center());
        if let Some(append) = &self.append {
            columns.push(side("append", self.append_width.unwrap_or(64.0), append()));
        }
        let row = Node::row(
            "item",
            Layout {
                padding: Some(16.0.into()),
                ..Layout::default()
            },
            12.0,
            columns,
        );
        Element::new(Rect::new(0.0)).with_children(0.0, vec![row])
    }
}

/** 将卡片条目一侧的内容排列在指定宽度内。 */
fn side(id: &str, width: f32, children: Vec<Node>) -> Node {
    Node::row(
        id,
        Layout {
            width: Some(width),
            ..Layout::default()
        },
        0.0,
        children,
    )
}
