/*! 浅色标题栏，包含左右操作区和独立居中的标题。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Label,
    Layout, Node, VisualState,
};

use crate::{ore_ui::rect, oreui_colors::INK};

/** 标题区域的背景色。 */
pub(crate) const HEADER_FACE: u32 = 0xffe6e8eb;
/** 标题区域的边线色。 */
pub(crate) const HEADER_EDGE: u32 = 0xffa1a3a5;
/** 标题条的标准高度。 */
const BAR_HEIGHT: f32 = 40.0;
/** 标题条外框的边线厚度。 */
const BAR_EDGE: f32 = 4.0;
/** 标题条两侧操作区的宽度。 */
const SIDE_WIDTH: f32 = 42.0;

/** 适合设置页和独立页面的原生标题栏。 */
#[derive(Default)]
pub struct MinecraftHeader {
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 替换默认标题的组合内容。 */
    title_content: Option<crate::NodeContent>,
    /** 左侧内容。 */
    left: Option<crate::NodeContent>,
    /** 右侧内容。 */
    right: Option<crate::NodeContent>,
    /** 标题两侧操作区域的预留宽度。 */
    side_width: Option<f32>,
}

impl MinecraftHeader {
    /** 创建高度为 40 逻辑像素的标题栏。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置居中的响应式标题文案。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /** 使用声明式节点代替默认标题。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title_content = Some(Rc::new(compose));
        self
    }

    /** 声明左侧内容。 */
    pub fn left(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.left = Some(Rc::new(compose));
        self
    }

    /** 声明右侧内容。 */
    pub fn right(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.right = Some(Rc::new(compose));
        self
    }

    /** 同时设置两侧区域的宽度，保留标题居中。 */
    pub fn side_width(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.side_width = Some(width);
        }
        self
    }

    /** 使用标题栏的默认高度创建节点。 */
    pub fn into_node(self, id: impl Into<String>, mut layout: Layout) -> Node {
        layout.height.get_or_insert(BAR_HEIGHT);
        Node::component(id, layout, self)
    }
}

impl Component for MinecraftHeader {
    /** 将标题栏的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let side = self.side_width.unwrap_or(SIDE_WIDTH);
        let height = BAR_HEIGHT - BAR_EDGE;
        let title = if let Some(content) = &self.title_content {
            content()
        } else if let Some(title) = &self.title {
            let title = BarLabel::new(title.clone(), context.font_size(30.0).min(height), height)
                .centered();
            vec![Node::component("label", Layout::default(), title)]
        } else {
            Vec::new()
        };
        let children = vec![
            bar_slot("left", Some(side), height, 0.0, self.left.as_ref()),
            Node::row(
                "center",
                Layout {
                    height: Some(height),
                    ..Layout::default()
                },
                0.0,
                title,
            ),
            bar_slot("right", Some(side), height, 0.0, self.right.as_ref()),
        ];
        let content = Node::row("bar", Layout::default(), 0.0, children);
        Element::new(HeaderSurface(side)).with_children(0.0, vec![content])
    }
}

/** 构建标题条中用于放置自定义内容的区域。 */
pub(crate) fn bar_slot(
    id: &str,
    width: Option<f32>,
    height: f32,
    gap: f32,
    slot: Option<&crate::NodeContent>,
) -> Node {
    Node::row(
        id,
        Layout {
            width,
            height: Some(height),
            /* 固定操作区先保留命中面积，窄屏优先缩短中间标题。 */
            flex_shrink: width.map(|_| 0.0),
            ..Layout::default()
        },
        gap,
        slot.map_or_else(Vec::new, |compose| compose()),
    )
}

/** 绘制标题栏的表面与边线。 */
struct HeaderSurface(/** 标题栏两端装饰各自预留的逻辑宽度。 */ f32);

impl ElementExt for HeaderSurface {
    /** 使用标题条的标准高度。 */
    fn height(&self) -> f32 {
        BAR_HEIGHT
    }

    /** 绘制标题条的表面与边线。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let edge = BAR_EDGE.min(bounds.height);
        let height = bounds.height - edge;
        rect(out, bounds.x, bounds.y, bounds.width, height, HEADER_FACE);
        rect(
            out,
            bounds.x,
            bounds.y + height,
            bounds.width,
            edge,
            0xffb1b2b5,
        );
        let side = self.0.min(bounds.width * 0.5);
        if side < 4.0 {
            return;
        }
        let left = bounds.x + side - 4.0;
        let right = bounds.x + bounds.width - side;
        rect(out, left, bounds.y, 2.0, height, 0xffffffff);
        rect(out, left + 2.0, bounds.y, 2.0, height, HEADER_EDGE);
        rect(out, right, bounds.y, 2.0, height, 0xffffffff);
        rect(out, right + 2.0, bounds.y, 2.0, height, HEADER_EDGE);
    }
}

/** 在面板标题或底栏中绘制单行标签。 */
pub(crate) struct BarLabel {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 文本测量与绘制共用的逻辑字号。 */
    size: f32,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Binding<u32>>,
    /** 标题是否居中。 */
    centered: bool,
}

impl BarLabel {
    /** 按给定文本、字号和行高创建标签。 */
    pub(crate) fn new(text: Binding<String>, size: f32, height: f32) -> Self {
        Self {
            text,
            size,
            height,
            color: None,
            centered: false,
        }
    }

    /** 让标题在可用范围内居中。 */
    pub(crate) fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /** 设置标签颜色。 */
    pub(crate) fn color(mut self, color: Binding<u32>) -> Self {
        self.color = Some(color);
        self
    }
}

impl Component for BarLabel {
    /** 为标题栏文字配置内容和字号。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self {
            text: self.text.clone(),
            size: self.size,
            height: self.height,
            color: self.color.clone(),
            centered: self.centered,
        })
    }
}

impl ElementExt for BarLabel {
    /** 使用标题栏分配的标签高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 按标题栏标签的文字样式绘制内容。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let inner = padding.unwrap_or_default().apply(bounds);
        let color = self.color.as_ref().map_or(INK, Binding::get);
        Label::paint_text(
            out,
            &self.text.get(),
            inner,
            self.size,
            color,
            self.centered,
        );
    }
}
