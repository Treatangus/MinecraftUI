//! 在控件之间绘制 Ore UI 的水平或垂直分隔线。

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Control, Element, ElementExt, Insets,
    Layout, Node, VisualState,
};

use crate::ore_ui::rect;
use crate::oreui_colors::{DISABLED_EDGE, INK};
use crate::oreui_size::BORDER_WIDTH as THICKNESS;

const VERTICAL_HEIGHT: f32 = 24.0;

/// 定向分隔线，默认使用 Ore UI 的边框颜色。
#[derive(Clone)]
pub struct MinecraftDivider {
    disabled: Binding<bool>,
    color: u32,
    vertical: bool,
    decorative: bool,
}

impl Default for MinecraftDivider {
    fn default() -> Self {
        Self::new()
    }
}

impl MinecraftDivider {
    /// 创建占两逻辑像素高度的水平分隔线。
    pub fn new() -> Self {
        Self {
            disabled: false.into(),
            color: INK,
            vertical: false,
            decorative: true,
        }
    }

    /// 设置启用时的分隔线颜色。
    pub fn color(mut self, color: u32) -> Self {
        self.color = color;
        self
    }

    /// 按响应式状态切换禁用色。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 启用竖线，在横向容器中分隔相邻控件。
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// 声明是否仅用作装饰。平台无障碍接入前可通过 `is_decorative` 查询。
    pub fn decorative(mut self, decorative: bool) -> Self {
        self.decorative = decorative;
        self
    }

    /// 查询当前声明的装饰标志。
    pub fn is_decorative(&self) -> bool {
        self.decorative
    }

    /// 声明节点。竖线默认占两逻辑像素宽，可通过布局参数指定高度。
    pub fn into_node(self, id: impl Into<String>, mut layout: Layout) -> Node {
        if self.vertical {
            let padding = layout.padding.unwrap_or_default();
            layout
                .width
                .get_or_insert(THICKNESS + padding.left + padding.right);
        }
        Node::component(id, layout, self)
    }

    fn line_height(&self) -> f32 {
        if self.vertical {
            VERTICAL_HEIGHT
        } else {
            THICKNESS
        }
    }

    fn paint_line(&self, bounds: Bounds, out: &mut Vec<Command>) {
        let color = if self.disabled.get() {
            DISABLED_EDGE
        } else {
            self.color
        };
        let mut line = bounds;
        if self.vertical {
            line.width = THICKNESS.min(bounds.width);
            line.x += (bounds.width - line.width) * 0.5;
        } else {
            line.height = THICKNESS.min(bounds.height);
            line.y += (bounds.height - line.height) * 0.5;
        }
        rect(out, line.x, line.y, line.width, line.height, color);
    }
}

impl Component for MinecraftDivider {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(DividerLine(self.clone()))
    }
}

struct DividerLine(MinecraftDivider);

impl ElementExt for DividerLine {
    fn height(&self) -> f32 {
        self.0.line_height()
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.0
            .paint_line(padding.unwrap_or_default().apply(bounds), out);
    }
}

impl Control for MinecraftDivider {
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    fn height(&self) -> f32 {
        self.line_height()
    }

    fn disabled(&self) -> bool {
        self.disabled.get()
    }

    fn paint(&self, bounds: Bounds, _: VisualState, out: &mut Vec<Command>) {
        self.paint_line(bounds, out);
    }

    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint_line(padding.apply(bounds), out);
    }
}
