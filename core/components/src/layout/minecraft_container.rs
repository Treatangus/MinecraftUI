/*! 居中排列内容并按视口断点限制页面宽度的容器。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect,
};

use crate::minecraft_grid_column::MinecraftGridBreakpoint;

/** 容器水平方向的默认内边距。 */
const HORIZONTAL_PADDING: f32 = 12.0;

/** 应用的内容边界。默认使用随视口宽度变化的最大宽度。 */
#[derive(Clone, Default)]
pub struct MinecraftContainer {
    /** 是否使用全部可用宽度。 */
    fluid: bool,
    /** 用于选择断点的视口逻辑宽度。 */
    viewport_width: Option<Binding<f32>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftContainer {
    /** 创建带默认水平内边距的容器。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 使用父容器分配的全部宽度。 */
    pub fn fluid(mut self, fluid: bool) -> Self {
        self.fluid = fluid;
        self
    }

    /** 绑定视口逻辑宽度，供非全宽容器选择断点。 */
    pub fn viewport_width(mut self, width: impl Into<Binding<f32>>) -> Self {
        self.viewport_width = Some(width.into());
        self
    }

    /** 声明在容器内容区垂直排列的子节点。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置容器内相邻子节点的垂直间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /** 按视口和父级分配宽度计算内边距以内的空间，可供嵌套栅格使用。 */
    pub fn content_width(viewport_width: f32, available_width: f32, fluid: bool) -> f32 {
        let width = if fluid {
            available_width
        } else {
            available_width.min(max_width(viewport_width).unwrap_or(f32::MAX))
        };
        (width - HORIZONTAL_PADDING * 2.0).max(0.0)
    }
}

impl Component for MinecraftContainer {
    /** 将容器的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let cap = if self.fluid {
            None
        } else {
            self.viewport_width
                .as_ref()
                .map(Binding::get)
                .and_then(max_width)
        };
        let content = Node::column(
            "content",
            Layout {
                width: cap,
                padding: Some(Insets::new(
                    HORIZONTAL_PADDING,
                    0.0,
                    HORIZONTAL_PADDING,
                    0.0,
                )),
                ..Layout::default()
            },
            self.gap,
            self.content.as_ref().map_or_else(Vec::new, |slot| slot()),
        );
        /* 空白两侧平分剩余空间，断点变化时中间内容保留原来的父级。 */
        let margin = Layout {
            width: cap.is_none().then_some(0.0),
            ..Layout::default()
        };
        let row = Node::row(
            "frame",
            Layout::default(),
            0.0,
            vec![
                Node::column("left", margin, 0.0, Vec::new()),
                content,
                Node::column("right", margin, 0.0, Vec::new()),
            ],
        );
        Element::new(Rect::new(0.0)).with_children(0.0, vec![row])
    }
}

/** 根据当前宽度限制确定容器的最大可用宽度。 */
fn max_width(viewport_width: f32) -> Option<f32> {
    use MinecraftGridBreakpoint::{Lg, Md, Sm, Xl, Xs, Xxl};
    match MinecraftGridBreakpoint::from_width(viewport_width) {
        Xs => None,
        Sm => Some(540.0),
        Md => Some(720.0),
        Lg => Some(960.0),
        Xl => Some(1140.0),
        Xxl => Some(1320.0),
    }
}
