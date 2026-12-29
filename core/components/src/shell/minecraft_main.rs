/*! 放置页面主要内容，并为固定区域保留布局空间。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Component, ComponentContext, Element, Insets, Layout, Length, Node, Rect, Signal,
};

use crate::{MinecraftScrollView, MinecraftScrollbarPlacement};

/** 页面内容四周预留的逻辑像素。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MinecraftLayoutOffsets {
    /** 顶部内容占用的逻辑高度。 */
    pub top: f32,
    /** 底部内容占用的逻辑高度。 */
    pub bottom: f32,
    /** 起始侧区域占用的逻辑宽度。 */
    pub start: f32,
    /** 结束侧区域占用的逻辑宽度。 */
    pub end: f32,
}

/** 应用页面的主内容，可设置独立滚动的有限高度。 */
#[derive(Default)]
pub struct MinecraftMain {
    /** 各边预留的空间。 */
    offsets: MinecraftLayoutOffsets,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 正文滚动视口的逻辑高度。 */
    scroll_height: Option<f32>,
    /** 与宿主同步的逻辑滚动偏移。 */
    scroll_offset: Option<Signal<f32>>,
    /** 滚动条是否覆盖正文或额外占用宽度。 */
    scrollbar_placement: MinecraftScrollbarPlacement,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftMain {
    /** 创建随内容自然伸展的页面主体。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置为覆盖式区域留出的边距。结构式停靠由 `MinecraftLayout` 自行分配。 */
    pub fn offsets(mut self, offsets: MinecraftLayoutOffsets) -> Self {
        self.offsets = offsets;
        self
    }

    /** 声明具有独立输入与焦点的页面内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置正文的纵向间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /** 将正文限制为独立滚动的视口。高度单位为逻辑像素。 */
    pub fn scroll_height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 0.0 {
            self.scroll_height = Some(height);
        }
        self
    }

    /** 与外部导航共享主内容滚动位置。 */
    pub fn bind_scroll_offset(mut self, offset: impl Into<Signal<f32>>) -> Self {
        self.scroll_offset = Some(offset.into());
        self
    }

    /** 选择为滚动条保留位置，或让它覆盖在正文边缘。 */
    pub fn scrollbar_placement(mut self, placement: MinecraftScrollbarPlacement) -> Self {
        self.scrollbar_placement = placement;
        self
    }
}

impl Component for MinecraftMain {
    /** 将主体区域的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        let offsets = Insets::new(
            self.offsets.start,
            self.offsets.top,
            self.offsets.end,
            self.offsets.bottom,
        );
        let bounded = context.layout().has_bounded_height();
        let content = if self.scroll_height.is_some() || bounded {
            let mut scroll = MinecraftScrollView::new(Vec::new())
                .with_children()
                .scrollbar_placement(self.scrollbar_placement);
            if let Some(offset) = &self.scroll_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            Node::component_with_children(
                "scroll",
                Layout {
                    height: self.scroll_height,
                    height_rule: self.scroll_height.is_none().then_some(Length::Fill),
                    padding: Some(Insets::default()),
                    ..Layout::default()
                },
                scroll,
                self.gap,
                children,
            )
        } else {
            Node::column("content", Layout::default(), self.gap, children)
        };
        let main = Node::column(
            "main",
            Layout {
                padding: Some(offsets),
                height_rule: bounded.then_some(Length::Fill),
                ..Layout::default()
            },
            0.0,
            vec![content],
        );
        Element::new(Rect::new(0.0)).with_children(0.0, vec![main])
    }
}
