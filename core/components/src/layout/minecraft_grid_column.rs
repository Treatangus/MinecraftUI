/*! 响应式栅格列的尺寸、偏移、顺序和子内容。 */

use std::rc::Rc;

use minecraftui_runtime::{Component, ComponentContext, Element, Layout, Node, Rect};

/** 栅格系统一行可分配的总份数。 */
pub(crate) const GRID_UNITS: u8 = 12;
/** 相邻网格列之间的间距。 */
pub(crate) const GRID_GUTTER: f32 = 24.0;

/** 按视口逻辑像素划分的移动优先断点。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftGridBreakpoint {
    /** 可用宽度小于 600 时采用的断点。 */
    #[default]
    Xs,
    /** 可用宽度从 600 开始的断点。 */
    Sm,
    /** 可用宽度从 960 开始的断点。 */
    Md,
    /** 可用宽度从 1280 开始的断点。 */
    Lg,
    /** 可用宽度从 1920 开始的断点。 */
    Xl,
    /** 可用宽度从 2560 开始的断点。 */
    Xxl,
}

impl MinecraftGridBreakpoint {
    /** 选择当前宽度能达到的最大断点。 */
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

    /** 从当前断点向较小断点查找最近一次显式配置。 */
    pub(crate) fn resolve<T: Copy>(self, values: &[Option<T>; 6]) -> Option<T> {
        values[..=self as usize]
            .iter()
            .rev()
            .flatten()
            .copied()
            .next()
    }
}

/** 表示固定列跨度或等分剩余宽度。 */
#[derive(Clone, Copy)]
enum Span {
    /** 占用指定数量的栅格列。 */
    Units(/** 所占的栅格列数。 */ u8),
    /** 参与当前行的剩余宽度均分。 */
    Equal,
}

/** 从当前断点解析的跨度、偏移和顺序。 */
pub(crate) struct ColumnLayout {
    /** 当前断点上占用的列数，未指定时均分剩余空间。 */
    pub span: Option<u8>,
    /** 列前预留的栅格单位数。 */
    pub offset: u8,
    /** 当前断点的排列优先级。 */
    pub order: i8,
}

/** 可独立承载内容，也可加入 `MinecraftGridRow` 以解析栅格尺寸。 */
#[derive(Clone, Default)]
pub struct MinecraftGridColumn {
    /** 具有独立样式的文本片段。 */
    spans: [Option<Span>; 6],
    /** 各边预留的空间。 */
    offsets: [Option<u8>; 6],
    /** 各栅格断点的列顺序。 */
    orders: [Option<i8>; 6],
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 栅格行向本列分配的间距。 */
    gutter: Option<f32>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftGridColumn {
    /** 创建均分剩余空间的列。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置基础列宽，取值为 1 至 12。 */
    pub fn cols(self, cols: u8) -> Self {
        self.cols_at(MinecraftGridBreakpoint::Xs, cols)
    }

    /** 设置指定断点及以上的列宽，直到更高断点覆盖。 */
    pub fn cols_at(mut self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        if (1..=GRID_UNITS).contains(&cols) {
            self.spans[breakpoint as usize] = Some(Span::Units(cols));
        }
        self
    }

    /** 从指定断点开始与其他等宽列均分剩余空间。 */
    pub fn equal_width_at(mut self, breakpoint: MinecraftGridBreakpoint) -> Self {
        self.spans[breakpoint as usize] = Some(Span::Equal);
        self
    }

    /** 设置基础左偏移的列数。 */
    pub fn offset(self, cols: u8) -> Self {
        self.offset_at(MinecraftGridBreakpoint::Xs, cols)
    }

    /** 设置断点左偏移。布局会限制偏移，确保本列保留可用宽度。 */
    pub fn offset_at(mut self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        if cols <= GRID_UNITS {
            self.offsets[breakpoint as usize] = Some(cols);
        }
        self
    }

    /** 设置基础排列顺序。`-1` 优先，`13` 最后，同值遵循声明顺序。 */
    pub fn order(self, order: i8) -> Self {
        self.order_at(MinecraftGridBreakpoint::Xs, order)
    }

    /** 设置指定断点的排列顺序。 */
    pub fn order_at(mut self, breakpoint: MinecraftGridBreakpoint, order: i8) -> Self {
        if (-1..=13).contains(&order) {
            self.orders[breakpoint as usize] = Some(order);
        }
        self
    }

    /** 声明列内按纵向排列的子内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置列内子节点间距，单位为逻辑像素。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /** 将栅格行的间距应用于此列。 */
    pub(crate) fn with_gutter(mut self, gutter: f32) -> Self {
        self.gutter = Some(gutter);
        self
    }

    /** 合并跨度、偏移和排序的断点覆盖值。 */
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

impl Component for MinecraftGridColumn {
    /** 将栅格列的声明与当前挂载状态组合成可布局元素。 */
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
