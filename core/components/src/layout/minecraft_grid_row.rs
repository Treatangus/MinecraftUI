/*! 根据断点排列声明式栅格列，并在 12 列边界换行。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect,
};

use crate::minecraft_grid_column::{
    ColumnLayout, GRID_GUTTER, GRID_UNITS, MinecraftGridBreakpoint, MinecraftGridColumn,
};

/** 一行内剩余宽度的分配方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftGridJustify {
    /** 沿主轴起始端对齐。 */
    #[default]
    Start,
    /** 水平或垂直居中。 */
    Center,
    /** 沿主轴结束端对齐。 */
    End,
    /** 每列两侧分配相同空白。 */
    SpaceAround,
    /** 剩余空间均分到相邻列之间。 */
    SpaceBetween,
    /** 行首、行尾和各列之间的空白相同。 */
    SpaceEvenly,
}

/** 按响应式比例放置栅格列。每行最多容纳 12 个单位。 */
#[derive(Default)]
pub struct MinecraftGridRow {
    /** 是否采用紧凑的列间距。 */
    dense: bool,
    /** 是否取消列间距。 */
    no_gutters: bool,
    /** 用于选择断点的视口逻辑宽度。 */
    viewport_width: Option<Binding<f32>>,
    /** 布局可分配的逻辑宽度。 */
    available_width: Option<Binding<f32>>,
    /** 各断点对应的剩余空间分配方式。 */
    justifications: [Option<MinecraftGridJustify>; 6],
    /** 按声明顺序保存的列配置。 */
    columns: Vec<(String, MinecraftGridColumn)>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
}

impl MinecraftGridRow {
    /** 创建使用标准间距的栅格行。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 将列内容之间的间距从 24 缩减到 8 逻辑像素。 */
    pub fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /** 移除列内的栅格间距，优先于紧凑模式。 */
    pub fn no_gutters(mut self, no_gutters: bool) -> Self {
        self.no_gutters = no_gutters;
        self
    }

    /** 设置选取断点的视口宽度，默认也用作整行分配宽度。 */
    pub fn viewport_width(mut self, width: impl Into<Binding<f32>>) -> Self {
        self.viewport_width = Some(width.into());
        self
    }

    /** 设置行所在区域的实际逻辑宽度。嵌套布局可单独绑定该值。 */
    pub fn available_width(mut self, width: impl Into<Binding<f32>>) -> Self {
        self.available_width = Some(width.into());
        self
    }

    /** 设置基础主轴排列方式。 */
    pub fn justify(self, justify: MinecraftGridJustify) -> Self {
        self.justify_at(MinecraftGridBreakpoint::Xs, justify)
    }

    /** 设置指定断点的主轴排列方式。 */
    pub fn justify_at(
        mut self,
        breakpoint: MinecraftGridBreakpoint,
        justify: MinecraftGridJustify,
    ) -> Self {
        self.justifications[breakpoint as usize] = Some(justify);
        self
    }

    /** 追加可按断点分配宽度、偏移和顺序的列。 */
    #[track_caller]
    pub fn column(mut self, column: MinecraftGridColumn) -> Self {
        self.push_column(column);
        self
    }

    /** 按声明位置记录栅格列，条件前插不改变其他列的身份。 */
    #[track_caller]
    pub(crate) fn push_column(&mut self, column: MinecraftGridColumn) {
        crate::append_child(&mut self.columns, column);
    }

    /** 追加一行普通节点。需要栅格列宽时使用 `column`。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 根据无间距、紧凑和标准模式选择列间距。 */
    fn gutter(&self) -> f32 {
        if self.no_gutters {
            0.0
        } else if self.dense {
            8.0
        } else {
            GRID_GUTTER
        }
    }

    /** 解析断点、重新排序并按十二列边界分行。 */
    fn rows(&self, container_width: f32) -> Vec<Node> {
        if self.columns.is_empty() {
            return Vec::new();
        }
        let viewport = read_width(self.viewport_width.as_ref());
        let width = read_width(self.available_width.as_ref())
            .unwrap_or(container_width)
            .min(container_width);
        let available = Some(width);
        let breakpoint = MinecraftGridBreakpoint::from_width(viewport.unwrap_or(width).min(width));
        let justify = breakpoint.resolve(&self.justifications).unwrap_or_default();
        let mut columns: Vec<_> = self
            .columns
            .iter()
            .map(|(id, column)| Column {
                id,
                column,
                layout: column.resolve(breakpoint),
            })
            .collect();
        columns.sort_by_key(|column| column.layout.order);

        /* 等宽列在换行时至少预留一个单位，避免被前一列的满宽吞没。 */
        let mut rows = Vec::new();
        let mut first = 0;
        let mut occupied = 0;
        for (index, column) in columns.iter().enumerate() {
            let units = column.layout.offset + column.layout.span.unwrap_or(1);
            if occupied + units > GRID_UNITS {
                rows.push(self.line(rows.len(), &columns[first..index], available, justify));
                first = index;
                occupied = 0;
            }
            occupied += units;
        }
        rows.push(self.line(rows.len(), &columns[first..], available, justify));
        rows
    }

    /** 将当前行的栅格单位换算成逻辑像素。 */
    fn line(
        &self,
        index: usize,
        columns: &[Column<'_>],
        available: Option<f32>,
        justify: MinecraftGridJustify,
    ) -> Node {
        let unit = available.unwrap_or(0.0) / f32::from(GRID_UNITS);
        let (before, between) = distribution(columns, unit, justify);
        let children = columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let indent = f32::from(column.layout.offset) * unit;
                let spacing = if index == 0 { before } else { 0.0 };
                let layout = Layout {
                    width: column
                        .layout
                        .span
                        .zip(available)
                        .map(|(cols, _)| f32::from(cols) * unit),
                    margin: Insets::new(indent + spacing, 0.0, 0.0, 0.0),
                    ..Layout::default()
                };
                Node::component(
                    column.id,
                    layout,
                    column.column.clone().with_gutter(self.gutter()),
                )
            })
            .collect();
        Node::row(
            format!("line_{index}"),
            Layout::default(),
            between,
            children,
        )
    }
}

impl Component for MinecraftGridRow {
    /** 将栅格行的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut rows = self.rows(context.available_width());
        if let Some(content) = &self.content {
            rows.push(Node::row(
                "content",
                Layout::default(),
                self.gutter(),
                content(),
            ));
        }
        Element::new(Rect::new(0.0)).with_children(0.0, rows)
    }
}

/** 经过断点解析并参与本行排序的列。 */
struct Column<'a> {
    /** 当前作用域内的稳定标识。 */
    id: &'a str,
    /** 当前列的内容与声明属性。 */
    column: &'a MinecraftGridColumn,
    /** 子内容的布局配置。 */
    layout: ColumnLayout,
}

/** 从绑定读取有限且非负的列宽。 */
fn read_width(binding: Option<&Binding<f32>>) -> Option<f32> {
    binding
        .map(Binding::get)
        .filter(|width| width.is_finite() && *width >= 0.0)
}

/** 按可用空间计算网格行内各列的分配方式。 */
fn distribution(columns: &[Column<'_>], unit: f32, justify: MinecraftGridJustify) -> (f32, f32) {
    use MinecraftGridJustify::{Center, End, SpaceAround, SpaceBetween, SpaceEvenly, Start};

    /* 等宽列自行占满余量，只有整行都是固定跨列数时才分配空白。 */
    let occupied = columns.iter().try_fold(0, |sum, column| {
        column
            .layout
            .span
            .map(|span| sum + span + column.layout.offset)
    });
    let spare = occupied.map_or(0.0, |used| f32::from(GRID_UNITS - used) * unit);
    let count = columns.len() as f32;
    match justify {
        Start => (0.0, 0.0),
        Center => (spare * 0.5, 0.0),
        End => (spare, 0.0),
        SpaceAround => (spare / (count * 2.0), spare / count),
        SpaceBetween => (0.0, spare / (count - 1.0).max(1.0)),
        SpaceEvenly => (spare / (count + 1.0), spare / (count + 1.0)),
    }
}
