//! 表格负责共享列宽、表头和行配色，单元格可以使用任意声明式内容。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Label, Layout, Node, SemanticRole, Sound, VisualState,
};

use crate::{
    ore_ui::{Bevel, paint_bevel, rect},
    oreui_colors::{BACKGROUND, INK, PRIMARY, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

const BORDER: f32 = 2.0;
const FONT_SIZE: f32 = 15.0;
const CELL_PADDING: f32 = 12.0;
const CAPTION_FACE: u32 = 0xff242425;
const HEADER_HIGHLIGHT: u32 = 0x1fffffff;
const HEADER_SHADOW: u32 = 0x2e000000;

type Slot = Rc<dyn Fn() -> Vec<Node>>;
type Activate = Rc<RefCell<dyn FnMut(InputSource)>>;

/// 单元格内置文本的水平对齐方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTableAlign {
    #[default]
    Start,
    Center,
    End,
}

/// 表格中的一列，可放置绑定文本、自定义子节点或按钮式表头。
#[derive(Clone)]
pub struct MinecraftTableCell {
    text: Binding<String>,
    align: MinecraftTableAlign,
    content: Option<Slot>,
    on_activate: Option<Activate>,
}

impl MinecraftTableCell {
    pub fn text(text: impl Into<Binding<String>>) -> Self {
        Self {
            text: text.into(),
            align: MinecraftTableAlign::default(),
            content: None,
            on_activate: None,
        }
    }

    /// 用自定义节点替换内置文本。布局由节点自身声明。
    pub fn content(compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        Self {
            content: Some(Rc::new(compose)),
            ..Self::text("")
        }
    }

    pub fn align(mut self, align: MinecraftTableAlign) -> Self {
        self.align = align;
        self
    }

    /// 将整个单元格作为可由指针或键盘激活的区域。
    pub fn on_activate(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

/// 带稳定标识的表格行。同一分区内的标识必须唯一。
#[derive(Clone)]
pub struct MinecraftTableRow {
    id: String,
    cells: Vec<MinecraftTableCell>,
    full_width: bool,
    height: Option<f32>,
}

impl MinecraftTableRow {
    pub fn new(id: impl Into<String>, cells: Vec<MinecraftTableCell>) -> Self {
        Self {
            id: id.into(),
            cells,
            full_width: false,
            height: None,
        }
    }

    /// 将单个单元格放入跨越全部列的行。
    pub fn spanning(id: impl Into<String>, cell: MinecraftTableCell) -> Self {
        Self {
            full_width: true,
            ..Self::new(id, vec![cell])
        }
    }

    /// 覆盖该行的固有高度。内容高度更大时仍由布局撑开。
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }
}

/// 代码绘制的表格。表头、表体和表尾共同使用同一份列宽。
pub struct MinecraftTable {
    caption: Binding<String>,
    hover: bool,
    striped: bool,
    disabled: Binding<bool>,
    widths: Vec<Option<f32>>,
    row_height: f32,
    head: Vec<MinecraftTableRow>,
    body: Vec<MinecraftTableRow>,
    foot: Vec<MinecraftTableRow>,
}

impl Default for MinecraftTable {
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
    pub fn new() -> Self {
        Self::default()
    }

    pub fn caption(mut self, caption: impl Into<Binding<String>>) -> Self {
        self.caption = caption.into();
        self
    }

    pub fn hover(mut self, hover: bool) -> Self {
        self.hover = hover;
        self
    }

    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    /// 禁用行高亮和表格提供的单元格激活。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 指定列宽。未指定的列均分剩余宽度。
    pub fn column_widths(mut self, widths: Vec<Option<f32>>) -> Self {
        self.widths = widths
            .into_iter()
            .map(|width| width.filter(|value| value.is_finite() && *value > 0.0))
            .collect();
        self
    }

    pub fn row_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.row_height = height;
        }
        self
    }

    /// 设置表头，每行使用稳定的 ID。
    pub fn header_rows(mut self, rows: Vec<MinecraftTableRow>) -> Self {
        self.head = rows;
        self
    }

    pub fn rows(mut self, rows: Vec<MinecraftTableRow>) -> Self {
        self.body = rows;
        self
    }

    pub fn footer_rows(mut self, rows: Vec<MinecraftTableRow>) -> Self {
        self.foot = rows;
        self
    }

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

struct TableFrame;

impl ElementExt for TableFrame {
    fn height(&self) -> f32 {
        BORDER * 2.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        paint_bevel(out, bounds, Bevel::flat(SURFACE));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Caption,
    Header,
    Body,
    Footer,
}

#[derive(Clone, Copy)]
struct RowPalette {
    kind: RowKind,
    zebra: bool,
    hover: bool,
    separator: bool,
}

struct TableRowComponent {
    row: MinecraftTableRow,
    widths: Rc<[Option<f32>]>,
    palette: RowPalette,
    row_height: f32,
    disabled: Binding<bool>,
}

impl Component for TableRowComponent {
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

struct RowPaint {
    widths: Rc<[Option<f32>]>,
    palette: RowPalette,
    height: f32,
}

impl ElementExt for RowPaint {
    fn height(&self) -> f32 {
        self.height
    }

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
    fn paint_column_rules(&self, out: &mut Vec<Command>, bounds: Bounds) {
        // 与水平容器采用同一分配顺序，分隔线贴合实际列尾。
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

struct TableCellComponent {
    cell: MinecraftTableCell,
    disabled: Binding<bool>,
    height: f32,
}

impl Component for TableCellComponent {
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

struct CellPaint {
    text: Option<Binding<String>>,
    align: MinecraftTableAlign,
    height: f32,
    disabled: Binding<bool>,
}

impl ElementExt for CellPaint {
    fn height(&self) -> f32 {
        self.height
    }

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
