/*! 表格负责共享列宽、表头和行配色，单元格可以使用任意声明式内容。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Label, Layout, Node, SemanticRole, Sound, VisualState,
};

use crate::{
    ore_ui::{Bevel, paint_bevel, rect},
    oreui_colors::{BACKGROUND, INK, PRIMARY, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

/** 表格边线的厚度。 */
const BORDER: f32 = 2.0;
/** 单元格默认字号。 */
const FONT_SIZE: f32 = 15.0;
/** 单元格内容内边距。 */
const CELL_PADDING: f32 = 12.0;
/** 表格说明行的背景色。 */
const CAPTION_FACE: u32 = 0xff242425;
/** 表头顶部的高光色。 */
const HEADER_HIGHLIGHT: u32 = 0x1fffffff;
/** 表头底部的阴影色。 */
const HEADER_SHADOW: u32 = 0x2e000000;

/** 单元格内置文本的水平对齐方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTableAlign {
    /** 沿主轴起始端对齐。 */
    #[default]
    Start,
    /** 水平或垂直居中。 */
    Center,
    /** 沿主轴结束端对齐。 */
    End,
}

/** 表格中的一列，可放置绑定文本、自定义子节点或按钮式表头。 */
#[derive(Clone)]
pub struct MinecraftTableCell {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 在可用空间中的对齐方式。 */
    align: MinecraftTableAlign,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
}

impl MinecraftTableCell {
    /** 设置显示文案，可传入响应式绑定。 */
    pub fn text(text: impl Into<Binding<String>>) -> Self {
        Self {
            text: text.into(),
            align: MinecraftTableAlign::default(),
            content: None,
            on_activate: None,
        }
    }

    /** 用自定义节点替换内置文本。布局由节点自身声明。 */
    pub fn content(compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        Self {
            content: Some(Rc::new(compose)),
            ..Self::text("")
        }
    }

    /** 指定内容在可用空间内的对齐方式。 */
    pub fn align(mut self, align: MinecraftTableAlign) -> Self {
        self.align = align;
        self
    }

    /** 将整个单元格作为可由指针或键盘激活的区域。 */
    pub fn on_activate(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

/** 带稳定标识的表格行。同一分区内的标识必须唯一。 */
#[derive(Clone)]
pub struct MinecraftTableRow {
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 按列顺序存放的单元格。 */
    cells: Vec<MinecraftTableCell>,
    /** 表格内容总宽度。 */
    full_width: bool,
    /** 逻辑高度，供测量与绘制使用。 */
    height: Option<f32>,
}

impl MinecraftTableRow {
    /** 以稳定的业务标识创建表格行。 */
    pub fn new(id: impl Into<String>, cells: Vec<MinecraftTableCell>) -> Self {
        Self {
            id: id.into(),
            cells,
            full_width: false,
            height: None,
        }
    }

    /** 将单个单元格放入跨越全部列的行。 */
    pub fn spanning(id: impl Into<String>, cell: MinecraftTableCell) -> Self {
        Self {
            full_width: true,
            ..Self::new(id, vec![cell])
        }
    }

    /** 覆盖该行的固有高度。内容高度更大时仍由布局撑开。 */
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }
}

/** 代码绘制的表格。表头、表体和表尾共同使用同一份列宽。 */
pub struct MinecraftTable {
    /** 表格说明文字。 */
    caption: Binding<String>,
    /** 是否在指针悬停时强调所在行。 */
    hover: bool,
    /** 是否交替绘制不同的行背景。 */
    striped: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 各列分配到的逻辑宽度。 */
    widths: Vec<Option<f32>>,
    /** 单行占用的逻辑高度。 */
    row_height: f32,
    /** 表头行。 */
    head: Vec<MinecraftTableRow>,
    /** 主体内容。 */
    body: Vec<MinecraftTableRow>,
    /** 表尾行。 */
    foot: Vec<MinecraftTableRow>,
}

impl Default for MinecraftTable {
    /** 返回表格的默认配置。 */
    fn default() -> Self {
        Self {
            caption: "".into(),
            hover: false,
            striped: false,
            disabled: false.into(),
            widths: Vec::new(),
            row_height: 40.0,
            head: Vec::new(),
            body: Vec::new(),
            foot: Vec::new(),
        }
    }
}

impl MinecraftTable {
    /** 创建表格。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置表格说明文字。 */
    pub fn caption(mut self, caption: impl Into<Binding<String>>) -> Self {
        self.caption = caption.into();
        self
    }

    /** 控制鼠标悬停时是否突出显示所在行。 */
    pub fn hover(mut self, hover: bool) -> Self {
        self.hover = hover;
        self
    }

    /** 交替使用两种行背景色。 */
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    /** 禁用行高亮和表格提供的单元格激活。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 指定列宽。未指定的列均分剩余宽度。 */
    pub fn column_widths(mut self, widths: Vec<Option<f32>>) -> Self {
        self.widths = widths
            .into_iter()
            .map(|width| width.filter(|value| value.is_finite() && *value > 0.0))
            .collect();
        self
    }

    /** 设置表格行高。 */
    pub fn row_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.row_height = height;
        }
        self
    }

    /** 设置表头，每行使用稳定的 ID。 */
    pub fn header_rows(mut self, rows: Vec<MinecraftTableRow>) -> Self {
        self.head = rows;
        self
    }

    /** 提供表格正文行。 */
    pub fn rows(mut self, rows: Vec<MinecraftTableRow>) -> Self {
        self.body = rows;
        self
    }

    /** 提供表尾汇总行。 */
    pub fn footer_rows(mut self, rows: Vec<MinecraftTableRow>) -> Self {
        self.foot = rows;
        self
    }

    /** 根据列约束与可用空间分配宽度。 */
    fn widths(&self) -> Rc<[Option<f32>]> {
        let column_count = self
            .head
            .iter()
            .chain(&self.body)
            .chain(&self.foot)
            .filter(|row| !row.full_width)
            .map(|row| row.cells.len())
            .max()
            .unwrap_or_default()
            .max(self.widths.len());
        let mut widths = self.widths.clone();
        widths.resize(column_count, None);
        widths.into()
    }

    /** 生成表头、正文或表尾的行节点。 */
    fn section(
        &self,
        name: &str,
        rows: &[MinecraftTableRow],
        kind: RowKind,
        widths: &Rc<[Option<f32>]>,
    ) -> Node {
        let children = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let body = kind == RowKind::Body;
                let palette = RowPalette {
                    kind,
                    zebra: body && self.striped && index % 2 == 1,
                    hover: body && self.hover && !row.full_width,
                    separator: !row.full_width && index + 1 < rows.len(),
                };
                Node::component(
                    row.id.clone(),
                    Layout::default(),
                    TableRowComponent {
                        row: row.clone(),
                        widths: widths.clone(),
                        palette,
                        row_height: row.height.unwrap_or(self.row_height),
                        disabled: self.disabled.clone(),
                    },
                )
            })
            .collect();
        Node::column(name, Layout::default(), 0.0, children)
    }
}

impl Component for MinecraftTable {
    /** 将表格的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let widths = self.widths();
        let mut sections = Vec::with_capacity(4);
        let caption = self.caption.get();
        if !caption.is_empty() {
            sections.push(Node::component(
                "caption",
                Layout::default(),
                TableRowComponent {
                    row: MinecraftTableRow::spanning("caption", MinecraftTableCell::text(caption)),
                    widths: widths.clone(),
                    palette: RowPalette {
                        kind: RowKind::Caption,
                        zebra: false,
                        hover: false,
                        separator: true,
                    },
                    row_height: self.row_height,
                    disabled: self.disabled.clone(),
                },
            ));
        }
        sections.push(self.section("header", &self.head, RowKind::Header, &widths));
        sections.push(self.section("body", &self.body, RowKind::Body, &widths));
        sections.push(self.section("footer", &self.foot, RowKind::Footer, &widths));
        let grid = Node::column(
            "grid",
            Layout {
                margin: BORDER.into(),
                ..Layout::default()
            },
            0.0,
            sections,
        );
        Element::new(TableFrame).with_children(0.0, vec![grid])
    }
}

/** 表格的外边缘和表面。 */
struct TableFrame;

impl ElementExt for TableFrame {
    /** 为表格上下两条边线预留高度。 */
    fn height(&self) -> f32 {
        BORDER * 2.0
    }

    /** 绘制整张表格的立体外框。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        paint_bevel(out, bounds, Bevel::flat(SURFACE));
    }
}

/** 决定标题、表头、数据和表尾使用的排版。 */
#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    /** 表格说明行。 */
    Caption,
    /** 列标题行。 */
    Header,
    /** 数据内容行。 */
    Body,
    /** 表格尾部行。 */
    Footer,
}

/** 表格行各交互状态的背景与文字配色。 */
#[derive(Clone, Copy)]
struct RowPalette {
    /** 决定行或条目的绘制方式。 */
    kind: RowKind,
    /** 当前行是否使用交替背景。 */
    zebra: bool,
    /** 是否启用当前行的悬停样式。 */
    hover: bool,
    /** 是否需要绘制行分隔线。 */
    separator: bool,
}

/** 将列宽分配给同一行的单元格。 */
struct TableRowComponent {
    /** 当前行的数据与布局。 */
    row: MinecraftTableRow,
    /** 各列分配到的逻辑宽度。 */
    widths: Rc<[Option<f32>]>,
    /** 从当前主题计算出的配色。 */
    palette: RowPalette,
    /** 单行占用的逻辑高度。 */
    row_height: f32,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
}

impl Component for TableRowComponent {
    /** 按整行或分列布局计算各单元格的宽度。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let widths: Rc<[Option<f32>]> = if self.row.full_width {
            Rc::new([None])
        } else {
            self.widths.clone()
        };
        let cells = widths
            .iter()
            .enumerate()
            .map(|(index, width)| {
                let cell = self
                    .row
                    .cells
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| MinecraftTableCell::text(""));
                Node::component(
                    index.to_string(),
                    Layout {
                        width: *width,
                        ..Layout::default()
                    },
                    TableCellComponent {
                        cell,
                        disabled: self.disabled.clone(),
                        height: self.row_height,
                    },
                )
            })
            .collect();
        let row = Node::row("cells", Layout::default(), 0.0, cells);
        let element = Element::new(RowPaint {
            widths,
            palette: self.palette,
            height: self.row_height,
        })
        .with_children(0.0, vec![row]);
        if self.palette.hover {
            element.with_activation(Activation::new(
                SemanticRole::Backdrop,
                self.disabled.clone(),
                |_| None,
            ))
        } else {
            element
        }
    }
}

/** 绘制表格行背景和列分隔线。 */
struct RowPaint {
    /** 各列分配到的逻辑宽度。 */
    widths: Rc<[Option<f32>]>,
    /** 从当前主题计算出的配色。 */
    palette: RowPalette,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
}

impl ElementExt for RowPaint {
    /** 采用当前表格行的逻辑高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制表格行的底色和分隔边线。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let hovered = self.palette.hover && state.hovered;
        let color = match self.palette.kind {
            RowKind::Caption => CAPTION_FACE,
            RowKind::Header => SURFACE_LIGHT,
            _ if hovered => SURFACE_LIGHT,
            _ if self.palette.zebra => BACKGROUND,
            _ => SURFACE,
        };
        rect(out, bounds.x, bounds.y, bounds.width, bounds.height, color);
        if self.palette.kind == RowKind::Header {
            rect(
                out,
                bounds.x,
                bounds.y,
                bounds.width,
                BORDER,
                HEADER_HIGHLIGHT,
            );
            rect(
                out,
                bounds.x,
                bounds.y + bounds.height - 2.0 * BORDER,
                bounds.width,
                BORDER,
                HEADER_SHADOW,
            );
        }
        if matches!(self.palette.kind, RowKind::Caption | RowKind::Header) {
            row_rule(out, bounds, BORDER, INK);
        } else if self.palette.separator {
            row_rule(out, bounds, 1.0, SURFACE_LIGHT);
        }
        if hovered {
            rect(
                out,
                bounds.x,
                bounds.y,
                BORDER * 2.0,
                bounds.height,
                PRIMARY,
            );
        }
        self.paint_column_rules(out, bounds);
    }
}

impl RowPaint {
    /** 按列的实际边缘绘制竖向分隔线。 */
    fn paint_column_rules(&self, out: &mut Vec<Command>, bounds: Bounds) {
        /* 与水平容器采用同一分配顺序，分隔线贴合实际列尾。 */
        let flexible = self.widths.iter().filter(|width| width.is_none()).count();
        let reserved: f32 = self.widths.iter().flatten().sum();
        let common = (bounds.width - reserved).max(0.0) / flexible.max(1) as f32;
        let mut used = 0.0;
        for width in self.widths.iter().take(self.widths.len().saturating_sub(1)) {
            let next = (used + width.unwrap_or(common)).min(bounds.width);
            if next > used && next < bounds.width {
                rect(
                    out,
                    bounds.x + next - 1.0,
                    bounds.y,
                    1.0,
                    bounds.height,
                    SURFACE_LIGHT,
                );
            }
            used = next;
        }
    }
}

/** 生成相邻表格行之间的分隔线。 */
fn row_rule(out: &mut Vec<Command>, bounds: Bounds, height: f32, color: u32) {
    rect(
        out,
        bounds.x,
        bounds.y + bounds.height - height,
        bounds.width,
        height,
        color,
    );
}

/** 将单元格文案或自定义内容放入指定列宽。 */
struct TableCellComponent {
    /** 当前单元格的显示配置。 */
    cell: MinecraftTableCell,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
}

impl Component for TableCellComponent {
    /** 为单元格配置内容、样式和交互目标。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let element = Element::new(CellPaint {
            text: self.cell.content.is_none().then(|| self.cell.text.clone()),
            align: self.cell.align,
            height: self.height,
            disabled: self.disabled.clone(),
        });
        let element = if let Some(content) = &self.cell.content {
            element.with_children(0.0, content())
        } else {
            element
        };
        if let Some(callback) = &self.cell.on_activate {
            let callback = callback.clone();
            element.with_activation(Activation::button(self.disabled.clone(), move |source| {
                callback.borrow_mut()(source);
                Some(Sound::Click)
            }))
        } else {
            element
        }
    }
}

/** 绘制单元格的文字和装饰。 */
struct CellPaint {
    /** 当前显示的文字。 */
    text: Option<Binding<String>>,
    /** 在可用空间中的对齐方式。 */
    align: MinecraftTableAlign,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
}

impl ElementExt for CellPaint {
    /** 沿用行布局为单元格分配的高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制单元格的背景、边线和文字。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        if state.focused && !self.disabled.get() {
            rect(out, bounds.x, bounds.y, bounds.width, BORDER, TEXT);
            row_rule(out, bounds, BORDER, TEXT);
            rect(out, bounds.x, bounds.y, BORDER, bounds.height, TEXT);
            rect(
                out,
                bounds.x + bounds.width - BORDER,
                bounds.y,
                BORDER,
                bounds.height,
                TEXT,
            );
        }
        let Some(text) = &self.text else {
            return;
        };
        let text = text.get();
        if text.is_empty() {
            return;
        }
        let mut content = padding
            .unwrap_or(Insets::new(CELL_PADDING, 0.0, CELL_PADDING, 0.0))
            .apply(bounds);
        if self.align == MinecraftTableAlign::End {
            let width = text.chars().map(Label::estimate).sum::<f32>() * FONT_SIZE;
            let offset = (content.width - width).max(0.0);
            content.x += offset;
            content.width -= offset;
        }
        let color = if self.disabled.get() {
            TEXT_MUTED
        } else {
            TEXT
        };
        Label::paint_text(
            out,
            &text,
            content,
            FONT_SIZE,
            color,
            self.align == MinecraftTableAlign::Center,
        );
    }
}
