//! 响应式栅格列的尺寸、偏移、顺序和子内容。

use std::rc::Rc;

use minecraftui_core::{Component, ComponentContext, Element, Layout, Node, Rect};

pub(crate) const GRID_UNITS: u8 = 12;
pub(crate) const GRID_GUTTER: f32 = 24.0;

/// 按视口逻辑像素划分的移动优先断点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftGridBreakpoint {
    #[default]
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
}

impl MinecraftGridBreakpoint {
    /// 选择当前宽度能达到的最大断点。
    pub fn from_width(width: f32) -> Self {
        match width {
            2560.0.. => Self::Xxl,
            1920.0.. => Self::Xl,
            1280.0.. => Self::Lg,
            960.0.. => Self::Md,
            600.0.. => Self::Sm,
            _ => Self::Xs,
        }
    }

    pub(crate) fn resolve<T: Copy>(self, values: &[Option<T>; 6]) -> Option<T> {
        values[..=self as usize]
            .iter()
            .rev()
            .flatten()
            .copied()
            .next()
    }
}

#[derive(Clone, Copy)]
enum Span {
    Units(u8),
    Equal,
}

pub(crate) struct ColumnLayout {
    pub span: Option<u8>,
    pub offset: u8,
    pub order: i8,
}

/// 可独立承载内容，也可加入 `MinecraftRow` 以解析栅格尺寸。
#[derive(Clone, Default)]
pub struct MinecraftCol {
    spans: [Option<Span>; 6],
    offsets: [Option<u8>; 6],
    orders: [Option<i8>; 6],
    content: Option<Rc<dyn Fn() -> Vec<Node>>>,
    gutter: Option<f32>,
    gap: f32,
}

impl MinecraftCol {
    /// 创建均分剩余空间的列。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置基础列宽，取值为 1 至 12。
    pub fn cols(self, cols: u8) -> Self {
        self.cols_at(MinecraftGridBreakpoint::Xs, cols)
    }

    /// 设置指定断点及以上的列宽，直到更高断点覆盖。
    pub fn cols_at(mut self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        if (1..=GRID_UNITS).contains(&cols) {
            self.spans[breakpoint as usize] = Some(Span::Units(cols));
        }
        self
    }

    /// 从指定断点开始与其他等宽列均分剩余空间。
    pub fn equal_width_at(mut self, breakpoint: MinecraftGridBreakpoint) -> Self {
        self.spans[breakpoint as usize] = Some(Span::Equal);
        self
    }

    /// 设置基础左偏移的列数。
    pub fn offset(self, cols: u8) -> Self {
        self.offset_at(MinecraftGridBreakpoint::Xs, cols)
    }

    /// 设置断点左偏移。布局会限制偏移，确保本列保留可用宽度。
    pub fn offset_at(mut self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        if cols <= GRID_UNITS {
            self.offsets[breakpoint as usize] = Some(cols);
        }
        self
    }

    /// 设置基础排列顺序。`-1` 优先，`13` 最后，同值遵循声明顺序。
    pub fn order(self, order: i8) -> Self {
        self.order_at(MinecraftGridBreakpoint::Xs, order)
    }

    /// 设置指定断点的排列顺序。
    pub fn order_at(mut self, breakpoint: MinecraftGridBreakpoint, order: i8) -> Self {
        if (-1..=13).contains(&order) {
            self.orders[breakpoint as usize] = Some(order);
        }
        self
    }

    /// 声明列内按纵向排列的子内容。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 设置列内子节点间距，单位为逻辑像素。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub(crate) fn with_gutter(mut self, gutter: f32) -> Self {
        self.gutter = Some(gutter);
        self
    }

    pub(crate) fn resolve(&self, breakpoint: MinecraftGridBreakpoint) -> ColumnLayout {
        let span = match breakpoint.resolve(&self.spans) {
            Some(Span::Units(cols)) => Some(cols),
            Some(Span::Equal) | None => None,
        };
        let offset = breakpoint
            .resolve(&self.offsets)
            .unwrap_or_default()
            .min(GRID_UNITS - span.unwrap_or(1));
        ColumnLayout {
            span,
            offset,
            order: breakpoint.resolve(&self.orders).unwrap_or_default(),
        }
    }
}

impl Component for MinecraftCol {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        let gutter = self.gutter.unwrap_or(GRID_GUTTER);
        let content = Node::column(
            "content",
            Layout {
                padding: Some((gutter * 0.5).into()),
                ..Layout::default()
            },
            self.gap,
            children,
        );
        Element::new(Rect::new(0.0)).with_children(0.0, vec![content])
    }
}
