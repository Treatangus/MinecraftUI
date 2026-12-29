/*! 用表格、复选框和分页组件组织可检索的数据列表。 */

use std::{
    cell::{Cell, RefCell},
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
    rc::Rc,
};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, InputSource,
    Insets, Label, Layout, Node, Rect, Signal, ValueChange, VisualState,
};

use crate::{
    MinecraftCheckbox, MinecraftPagination, MinecraftSelect, MinecraftSelectOption, MinecraftTable,
    MinecraftTableAlign, MinecraftTableCell, MinecraftTableRow,
    minecraft_spinner::{paint_spinner, spinner_phase},
    ore_ui::{Bevel, paint_framed, rect},
    oreui_colors::{INK, SURFACE, TEXT, TEXT_MUTED},
};

/** 数据表单行默认高度。 */
const ROW_HEIGHT: f32 = 46.0;
/** 空表提示占据的高度。 */
const EMPTY_HEIGHT: f32 = 168.0;
/** 表格操作控件的高度。 */
const CONTROL_HEIGHT: f32 = 40.0;
/** 行选择列预留的宽度。 */
const SELECT_WIDTH: f32 = 42.0;

/** 保留数值类型，使排序和显示各自使用合适的表示。 */
#[derive(Clone, Debug, Default, PartialEq)]
pub enum MinecraftDataValue {
    /** 空单元格。 */
    #[default]
    Empty,
    /** 文本值。 */
    Text(/** 单元格的原始字符串。 */ String),
    /** 浮点数值。 */
    Number(/** 用于数值比较和格式化的浮点值。 */ f64),
    /** 布尔值。 */
    Bool(/** 用于布尔排序与展示的真值。 */ bool),
}

impl MinecraftDataValue {
    /** 按单元格类型比较两个值。 */
    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Text(left), Self::Text(right)) => left.cmp(right),
            (Self::Number(left), Self::Number(right)) => left.total_cmp(right),
            (Self::Bool(left), Self::Bool(right)) => left.cmp(right),
            _ => self.kind().cmp(&other.kind()),
        }
    }

    /** 返回数据类型的排序次序。 */
    fn kind(&self) -> u8 {
        match self {
            Self::Empty => 0,
            Self::Number(_) => 1,
            Self::Bool(_) => 2,
            Self::Text(_) => 3,
        }
    }
}

impl std::fmt::Display for MinecraftDataValue {
    /** 将当前值写入格式化输出。 */
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => Ok(()),
            Self::Text(text) => out.write_str(text),
            Self::Number(number) => number.fmt(out),
            Self::Bool(value) => value.fmt(out),
        }
    }
}

impl From<&str> for MinecraftDataValue {
    /** 将输入转换为 MinecraftDataValue，保留原值的类型语义。 */
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for MinecraftDataValue {
    /** 将输入转换为 MinecraftDataValue，保留原值的类型语义。 */
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<f64> for MinecraftDataValue {
    /** 将输入转换为 MinecraftDataValue，保留原值的类型语义。 */
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<i32> for MinecraftDataValue {
    /** 将输入转换为 MinecraftDataValue，保留原值的类型语义。 */
    fn from(value: i32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<bool> for MinecraftDataValue {
    /** 将输入转换为 MinecraftDataValue，保留原值的类型语义。 */
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

/** 数据项的稳定标识和以列键索引的字段。 */
#[derive(Clone, Debug, PartialEq)]
pub struct MinecraftDataRow {
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 按业务键保存的值。 */
    values: BTreeMap<String, MinecraftDataValue>,
}

impl MinecraftDataRow {
    /** 同一数据集中各行的标识必须唯一。 */
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            values: BTreeMap::new(),
        }
    }

    /** 返回用于选择和刷新行内容的业务键。 */
    pub fn id(&self) -> &str {
        &self.id
    }

    /** 按列键设置当前行的单元格数据。 */
    pub fn cell(mut self, key: impl Into<String>, value: impl Into<MinecraftDataValue>) -> Self {
        self.values.insert(key.into(), value.into());
        self
    }

    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    pub fn value(&self, key: &str) -> &MinecraftDataValue {
        self.values.get(key).unwrap_or(&MinecraftDataValue::Empty)
    }
}

/** 为指定行和原始值生成表格单元格。 */
type RenderCell = Rc<dyn Fn(&MinecraftDataRow, &MinecraftDataValue, usize) -> MinecraftTableCell>;

/** 数据列的显示和排序定义。 */
#[derive(Clone)]
pub struct MinecraftDataColumn {
    /** 用于关联数据的业务键。 */
    key: String,
    /** 标题文案。 */
    title: Binding<String>,
    /** 是否允许用户按本列排序。 */
    sortable: bool,
    /** 在可用空间中的对齐方式。 */
    align: MinecraftTableAlign,
    /** 布局使用的逻辑宽度。 */
    width: Option<f32>,
    /** 可选的单元格呈现函数。 */
    render_cell: Option<RenderCell>,
}

impl MinecraftDataColumn {
    /** 按列键和表头创建数据列。 */
    pub fn new(key: impl Into<String>, title: impl Into<Binding<String>>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            sortable: true,
            align: MinecraftTableAlign::Start,
            width: None,
            render_cell: None,
        }
    }

    /** 设置是否允许用户按本列排序。 */
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /** 指定内容在可用空间内的对齐方式。 */
    pub fn align(mut self, align: MinecraftTableAlign) -> Self {
        self.align = align;
        self
    }

    /** 指定分配给当前内容的宽度。 */
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /** 使用当前行、字段和页内索引替换默认的文本单元格。 */
    pub fn render_cell(
        mut self,
        render: impl Fn(&MinecraftDataRow, &MinecraftDataValue, usize) -> MinecraftTableCell + 'static,
    ) -> Self {
        self.render_cell = Some(Rc::new(render));
        self
    }
}

/** 客户端处理全部数据，服务端模式直接显示外部提供的当前页。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftDataTableMode {
    /** 在本地执行排序、筛选和分页。 */
    #[default]
    Client,
    /** 将分页、排序和筛选交给外部数据源。 */
    Server,
}

/** 表格按列排序时采用的方向。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecraftDataSortOrder {
    /** 升序。 */
    Ascending,
    /** 降序。 */
    Descending,
}

/** 一条排序规则，包含目标列和排列方向。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinecraftDataSort {
    /** 参与排序的列键。 */
    pub key: String,
    /** 排序方向。 */
    pub order: MinecraftDataSortOrder,
}

/** 当前页从 1 开始。搜索在客户端按已声明的列匹配。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinecraftDataTableOptions {
    /** 当前页码。 */
    pub page: usize,
    /** 每页显示的行数。 */
    pub items_per_page: usize,
    /** 依优先级排列的排序条件。 */
    pub sort_by: Vec<MinecraftDataSort>,
    /** 当前的表格筛选词。 */
    pub search: String,
}

impl Default for MinecraftDataTableOptions {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            page: 1,
            items_per_page: 10,
            sort_by: Vec::new(),
            search: String::new(),
        }
    }
}

/** 加载时可按像素或数据行数指定表体高度。 */
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MinecraftDataLoadingHeight {
    /** 按固定的逻辑像素高度预留。 */
    Pixels(/** 加载区域占用的固定逻辑高度。 */ f32),
    /** 按行数计算预留高度。 */
    Rows(/** 用于计算加载区域高度的数据行数。 */ usize),
}

/** 保留排序、分页和行选择状态的数据表格。 */
pub struct MinecraftDataTable {
    /** 按声明顺序保存的列配置。 */
    columns: Vec<MinecraftDataColumn>,
    /** 表格或列表的行数据。 */
    rows: Binding<Rc<[MinecraftDataRow]>>,
    /** 当前使用的行为模式。 */
    mode: MinecraftDataTableMode,
    /** 服务端分页时的数据总条数。 */
    items_length: Binding<usize>,
    /** 与当前控件关联的配置。 */
    options: Option<Signal<MinecraftDataTableOptions>>,
    /** 每页条数的可选范围。 */
    items_per_page_options: Vec<usize>,
    /** 当前选中的业务项。 */
    selection: Option<Signal<Vec<String>>>,
    /** 是否显示选择列。 */
    show_select: bool,
    /** 是否允许多个排序条件。 */
    multi_sort: bool,
    /** 当前是否处于加载状态。 */
    loading: Binding<bool>,
    /** 是否自动计算加载占位高度。 */
    loading_auto_height: bool,
    /** 加载期间预留的区域高度。 */
    loading_height: Option<MinecraftDataLoadingHeight>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 没有记录时的占位文字。 */
    no_data_text: Binding<String>,
    /** 加载时显示的替代文案。 */
    loading_text: Binding<String>,
    /** 每页条数选择器的说明文字。 */
    items_per_page_text: Binding<String>,
    /** 空表格的自定义内容。 */
    no_data_content: Option<crate::NodeContent>,
    /** 加载期间的自定义内容。 */
    loading_content: Option<crate::NodeContent>,
    /** 分页或排序变化的回调。 */
    on_options_change: Option<crate::ChangeHandler<MinecraftDataTableOptions>>,
    /** 选中行的业务键变化回调。 */
    on_selection_change: Option<crate::ChangeHandler<Vec<String>>>,
}

impl Default for MinecraftDataTable {
    /** 返回数据表格的默认配置。 */
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            rows: Rc::<[MinecraftDataRow]>::from([]).into(),
            mode: MinecraftDataTableMode::Client,
            items_length: 0.into(),
            options: None,
            items_per_page_options: vec![10, 25, 50, 100],
            selection: None,
            show_select: false,
            multi_sort: false,
            loading: false.into(),
            loading_auto_height: true,
            loading_height: None,
            disabled: false.into(),
            no_data_text: "No data".into(),
            loading_text: "Loading…".into(),
            items_per_page_text: "Items per page".into(),
            no_data_content: None,
            loading_content: None,
            on_options_change: None,
            on_selection_change: None,
        }
    }
}

impl MinecraftDataTable {
    /** 创建数据表格。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 声明列、表头和单元格的呈现方式。 */
    pub fn columns(mut self, columns: Vec<MinecraftDataColumn>) -> Self {
        self.columns = columns;
        self
    }

    /** 接收固定数据或响应式快照。重绘时共享已有记录。 */
    pub fn rows(mut self, rows: impl Into<Binding<Rc<[MinecraftDataRow]>>>) -> Self {
        self.rows = rows.into();
        self
    }

    /** 选择数据表格的处理模式。 */
    pub fn mode(mut self, mode: MinecraftDataTableMode) -> Self {
        self.mode = mode;
        self
    }

    /** 设置服务端的总数据量。 */
    pub fn items_length(mut self, length: impl Into<Binding<usize>>) -> Self {
        self.items_length = length.into();
        self
    }

    /** 双向绑定分页、排序等表格选项。 */
    pub fn bind_options(mut self, options: impl Into<Signal<MinecraftDataTableOptions>>) -> Self {
        self.options = Some(options.into());
        self
    }

    /** 指定用户可选择的每页条数。 */
    pub fn items_per_page_options(mut self, options: Vec<usize>) -> Self {
        self.items_per_page_options = options;
        self
    }

    /** 双向绑定选中值，写入时保留原信号身份。 */
    pub fn bind_selection(mut self, selection: impl Into<Signal<Vec<String>>>) -> Self {
        self.selection = Some(selection.into());
        self
    }

    /** 在表格中显示行选择控件。 */
    pub fn show_select(mut self, show: bool) -> Self {
        self.show_select = show;
        self
    }

    /** 允许同时按多列排序。 */
    pub fn multi_sort(mut self, multi_sort: bool) -> Self {
        self.multi_sort = multi_sort;
        self
    }

    /** 设置加载状态。 */
    pub fn loading(mut self, loading: impl Into<Binding<bool>>) -> Self {
        self.loading = loading.into();
        self
    }

    /** 加载时按内容自动确定占位高度。 */
    pub fn loading_auto_height(mut self, auto: bool) -> Self {
        self.loading_auto_height = auto;
        self
    }

    /** 指定加载内容的占位高度。 */
    pub fn loading_height(mut self, height: MinecraftDataLoadingHeight) -> Self {
        self.loading_height = Some(height);
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 表格没有数据时显示的文案。 */
    pub fn no_data_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.no_data_text = text.into();
        self
    }

    /** 设置加载时显示的文案。 */
    pub fn loading_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.loading_text = text.into();
        self
    }

    /** 设置每页条数选择器的标签。 */
    pub fn items_per_page_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.items_per_page_text = text.into();
        self
    }

    /** 自定义空表格的内部布局。 */
    pub fn no_data_content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.no_data_content = Some(Rc::new(content));
        self
    }

    /** 自定义加载过程中的占位内容。 */
    pub fn loading_content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.loading_content = Some(Rc::new(content));
        self
    }

    /** 用户修改选项后调用。服务端模式在这里提交查询。 */
    pub fn on_options_change(
        mut self,
        callback: impl FnMut(ValueChange<MinecraftDataTableOptions>) + 'static,
    ) -> Self {
        self.on_options_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 行选择变更时返回业务键和输入来源。 */
    pub fn on_selection_change(
        mut self,
        callback: impl FnMut(ValueChange<Vec<String>>) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 应用筛选、排序与分页规则，确定当前展示的数据。 */
    fn project<'a>(
        &self,
        rows: &'a [MinecraftDataRow],
        options: &MinecraftDataTableOptions,
    ) -> Vec<&'a MinecraftDataRow> {
        if self.mode == MinecraftDataTableMode::Server {
            return rows.iter().collect();
        }
        let search = options.search.trim().to_lowercase();
        let mut rows: Vec<_> = rows
            .iter()
            .filter(|row| {
                search.is_empty()
                    || self.columns.iter().any(|column| {
                        row.value(&column.key)
                            .to_string()
                            .to_lowercase()
                            .contains(&search)
                    })
            })
            .collect();
        if !options.sort_by.is_empty() {
            /* 稳定排序保留所有排序字段均相同的记录顺序。 */
            rows.sort_by(|left, right| compare_rows(left, right, &options.sort_by));
        }
        rows
    }
}

impl Component for MinecraftDataTable {
    /** 将数据表格的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let state = context.state(TableState::default);
        let options_signal = self
            .options
            .clone()
            .unwrap_or_else(|| state.options.clone());
        let selection = self
            .selection
            .clone()
            .unwrap_or_else(|| state.selection.clone());
        let options = options_signal.get();
        let items_per_page = options.items_per_page.max(1);
        let rows = self.rows.get();
        let projected = self.project(&rows, &options);
        let item_count = match self.mode {
            MinecraftDataTableMode::Client => projected.len(),
            MinecraftDataTableMode::Server => self.items_length.get(),
        };
        let page_count = item_count.div_ceil(items_per_page).max(1);
        let page = options.page.clamp(1, page_count);
        let displayed = match self.mode {
            MinecraftDataTableMode::Client => {
                let first = (page - 1) * items_per_page;
                &projected[first..first.saturating_add(items_per_page).min(projected.len())]
            }
            MinecraftDataTableMode::Server => &projected,
        };
        let loading = self.loading.get();
        let disabled = {
            let disabled = self.disabled.clone();
            let loading = self.loading.clone();
            Binding::derive(move || disabled.get() || loading.get())
        };
        let change = Rc::new(TableChange {
            options: options_signal,
            selected_keys: {
                let selection = selection.clone();
                Binding::derive(move || Rc::new(selection.get().into_iter().collect()))
            },
            selection,
            on_options: self.on_options_change.clone(),
            on_selection: self.on_selection_change.clone(),
        });
        let header = self.header(&options, displayed, &change, &disabled);
        let body = if loading || displayed.is_empty() {
            let (height, custom, text) = if loading {
                let auto = self
                    .loading_auto_height
                    .then_some(state.body_height.get())
                    .flatten();
                (
                    self.loading_height
                        .and_then(loading_height)
                        .or(auto)
                        .unwrap_or(items_per_page as f32 * ROW_HEIGHT),
                    &self.loading_content,
                    self.loading_text.clone(),
                )
            } else {
                state.body_height.set(Some(EMPTY_HEIGHT));
                (
                    EMPTY_HEIGHT,
                    &self.no_data_content,
                    self.no_data_text.clone(),
                )
            };
            let custom = custom.clone();
            vec![
                MinecraftTableRow::spanning(
                    "state",
                    MinecraftTableCell::content(move || {
                        if let Some(custom) = &custom {
                            return custom();
                        }
                        vec![Node::component(
                            "status",
                            Layout::default(),
                            TableStatus {
                                text: text.clone(),
                                height,
                                loading,
                            },
                        )]
                    }),
                )
                .height(height),
            ]
        } else {
            state
                .body_height
                .set(Some(displayed.len() as f32 * ROW_HEIGHT));
            self.data_rows(displayed, &change, &disabled)
        };
        let widths = self
            .show_select
            .then_some(Some(SELECT_WIDTH))
            .into_iter()
            .chain(self.columns.iter().map(|column| column.width))
            .collect();
        let table = MinecraftTable::new()
            .hover(true)
            .disabled(disabled.clone())
            .row_height(ROW_HEIGHT)
            .column_widths(widths)
            .header_rows(vec![MinecraftTableRow::new("headers", header)])
            .rows(body);
        Element::new(Rect::new(0.0)).with_children(
            0.0,
            vec![
                Node::component("table", Layout::default(), table),
                self.footer(page, page_count, items_per_page, &change, &disabled),
            ],
        )
    }
}

/** 同一数据表格的交互与分页状态。 */
struct TableState {
    /** 与当前控件关联的配置。 */
    options: Signal<MinecraftDataTableOptions>,
    /** 当前选中的业务项。 */
    selection: Signal<Vec<String>>,
    /** 正文区域的逻辑高度。 */
    body_height: Cell<Option<f32>>,
}

impl Default for TableState {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            options: Signal::new(MinecraftDataTableOptions::default()),
            selection: Signal::new(Vec::new()),
            body_height: Cell::new(None),
        }
    }
}

/** 一次分页、排序或行选择产生的变更。 */
struct TableChange {
    /** 与当前控件关联的配置。 */
    options: Signal<MinecraftDataTableOptions>,
    /** 当前选中的业务项。 */
    selection: Signal<Vec<String>>,
    /** 当前选中行的业务键集合。 */
    selected_keys: Binding<Rc<HashSet<String>>>,
    /** 新选项的接收函数。 */
    on_options: Option<crate::ChangeHandler<MinecraftDataTableOptions>>,
    /** 新选择的接收函数。 */
    on_selection: Option<crate::ChangeHandler<Vec<String>>>,
}

impl TableChange {
    /** 提交新的分页或排序选项。 */
    fn options(&self, source: InputSource, edit: impl FnOnce(&mut MinecraftDataTableOptions)) {
        let old_value = self.options.get();
        let mut new_value = old_value.clone();
        edit(&mut new_value);
        if self.options.set(new_value.clone())
            && let Some(callback) = &self.on_options
        {
            callback.borrow_mut()(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
    }

    /** 切换指定行的选中状态。 */
    fn select(&self, keys: &[String], selected: ValueChange<bool>) {
        let old_value = self.selection.get();
        let mut new_value = old_value.clone();
        if selected.new_value {
            let mut existing: HashSet<_> = old_value.iter().map(String::as_str).collect();
            for key in keys {
                if existing.insert(key.as_str()) {
                    new_value.push(key.clone());
                }
            }
        } else {
            let keys: HashSet<_> = keys.iter().map(String::as_str).collect();
            new_value.retain(|key| !keys.contains(key.as_str()));
        }
        if self.selection.set(new_value.clone())
            && let Some(callback) = &self.on_selection
        {
            callback.borrow_mut()(ValueChange {
                old_value,
                new_value,
                source: selected.source,
            });
        }
    }
}

impl MinecraftDataTable {
    /** 生成列标题、排序入口和选择标记。 */
    fn header(
        &self,
        options: &MinecraftDataTableOptions,
        rows: &[&MinecraftDataRow],
        change: &Rc<TableChange>,
        disabled: &Binding<bool>,
    ) -> Vec<MinecraftTableCell> {
        let mut cells = Vec::with_capacity(self.columns.len() + usize::from(self.show_select));
        if self.show_select {
            let keys: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
            let inactive = keys.is_empty();
            let disabled = {
                let disabled = disabled.clone();
                Binding::derive(move || inactive || disabled.get())
            };
            cells.push(selection_cell(keys, change, disabled));
        }
        let multi_sort = self.multi_sort;
        let sorting = options.sort_by.clone();
        for column in &self.columns {
            let mut title = column.title.get();
            if column.sortable {
                title.push_str(match sort_order(&sorting, &column.key) {
                    None => " ◆",
                    Some(MinecraftDataSortOrder::Ascending) => " ▲",
                    Some(MinecraftDataSortOrder::Descending) => " ▼",
                });
            }
            let mut cell = MinecraftTableCell::text(title).align(column.align);
            if column.sortable {
                let key = column.key.clone();
                let change = change.clone();
                let disabled = disabled.clone();
                cell = cell.on_activate(move |source| {
                    if !disabled.get() {
                        change.options(source, |options| {
                            toggle_sort(&mut options.sort_by, &key, multi_sort)
                        });
                    }
                });
            }
            cells.push(cell);
        }
        cells
    }

    /** 按可见记录生成单元格与行选择入口。 */
    fn data_rows(
        &self,
        rows: &[&MinecraftDataRow],
        change: &Rc<TableChange>,
        disabled: &Binding<bool>,
    ) -> Vec<MinecraftTableRow> {
        rows.iter()
            .enumerate()
            .map(|(index, row)| {
                let mut cells =
                    Vec::with_capacity(self.columns.len() + usize::from(self.show_select));
                if self.show_select {
                    cells.push(selection_cell(
                        vec![row.id.clone()],
                        change,
                        disabled.clone(),
                    ));
                }
                cells.extend(self.columns.iter().map(|column| {
                    let value = row.value(&column.key);
                    column.render_cell.as_ref().map_or_else(
                        || MinecraftTableCell::text(value.to_string()).align(column.align),
                        |render| render(row, value, index),
                    )
                }));
                MinecraftTableRow::new(row.id.clone(), cells)
            })
            .collect()
    }

    /** 构造页码、条数与翻页控件。 */
    fn footer(
        &self,
        page: usize,
        page_count: usize,
        items_per_page: usize,
        change: &Rc<TableChange>,
        disabled: &Binding<bool>,
    ) -> Node {
        let mut sizes = self.items_per_page_options.clone();
        sizes.push(items_per_page);
        sizes.retain(|size| *size > 0);
        sizes.sort_unstable();
        sizes.dedup();
        let size_options: Vec<_> = sizes
            .iter()
            .map(|size| {
                let value = size.to_string();
                MinecraftSelectOption::new(value.clone(), value)
            })
            .collect();
        let set_size = change.clone();
        let page_size = MinecraftSelect::new(Signal::new(Some(items_per_page.to_string())))
            .options(size_options)
            .disabled(disabled.clone())
            .on_change(move |change| {
                let Some(size) = change
                    .new_value
                    .as_deref()
                    .and_then(|text| text.parse::<usize>().ok())
                else {
                    return;
                };
                set_size.options(change.source, |options| {
                    options.items_per_page = size;
                    options.page = 1;
                });
            });
        let set_page = change.clone();
        let pagination = MinecraftPagination::new()
            .length(page_count)
            .bind_page(Signal::new(page))
            .total_visible(3)
            .disabled(disabled.clone())
            .on_change(move |event| {
                set_page.options(event.source, |options| options.page = event.new_value);
            });
        let label = self.items_per_page_text.clone();
        Node::column(
            "footer",
            Layout {
                margin: Insets::new(0.0, 10.0, 0.0, 10.0),
                ..Layout::default()
            },
            8.0,
            vec![
                Node::row(
                    "page_size",
                    Layout::default(),
                    8.0,
                    vec![
                        Node::component("label", Layout::default(), FooterLabel(label)),
                        Node::component(
                            "size",
                            Layout {
                                width: Some(88.0),
                                ..Layout::default()
                            },
                            page_size,
                        ),
                    ],
                ),
                Node::component("pages", Layout::default(), pagination),
            ],
        )
    }
}

/** 构造用于选择表格行的单元格。 */
fn selection_cell(
    keys: Vec<String>,
    change: &Rc<TableChange>,
    disabled: Binding<bool>,
) -> MinecraftTableCell {
    let change = change.clone();
    MinecraftTableCell::content(move || {
        let selection = change.selected_keys.get();
        let selected = keys
            .iter()
            .filter(|key| selection.contains(key.as_str()))
            .count();
        let checked = selected == keys.len() && selected > 0;
        let update = change.clone();
        let keys = keys.clone();
        let checkbox = MinecraftCheckbox::new("")
            .bind_checked(Signal::new(checked))
            .indeterminate(selected > 0 && !checked)
            .disabled(disabled.clone())
            .on_change(move |selected| update.select(&keys, selected));
        let layout = Layout {
            margin: Insets::new(0.0, (ROW_HEIGHT - CONTROL_HEIGHT) * 0.5, 0.0, 0.0),
            padding: Some(Insets::new(9.0, 0.0, 9.0, 0.0)),
            ..Layout::default()
        };
        vec![Node::component("check", layout, checkbox)]
    })
}

/** 根据当前排序列比较两个数据行。 */
fn compare_rows(
    left: &MinecraftDataRow,
    right: &MinecraftDataRow,
    sort_by: &[MinecraftDataSort],
) -> Ordering {
    for sort in sort_by {
        let order = left.value(&sort.key).compare(right.value(&sort.key));
        if order != Ordering::Equal {
            return if sort.order == MinecraftDataSortOrder::Ascending {
                order
            } else {
                order.reverse()
            };
        }
    }
    Ordering::Equal
}

/** 查询指定列当前采用的排序方向。 */
fn sort_order(sort_by: &[MinecraftDataSort], key: &str) -> Option<MinecraftDataSortOrder> {
    sort_by
        .iter()
        .find(|sort| sort.key == key)
        .map(|sort| sort.order)
}

/** 响应列头操作并切换排序方向。 */
fn toggle_sort(sort_by: &mut Vec<MinecraftDataSort>, key: &str, multi_sort: bool) {
    let next = match sort_order(sort_by, key) {
        None => Some(MinecraftDataSortOrder::Ascending),
        Some(MinecraftDataSortOrder::Ascending) => Some(MinecraftDataSortOrder::Descending),
        Some(MinecraftDataSortOrder::Descending) => None,
    };
    sort_by.retain(|sort| multi_sort && sort.key != key);
    if let Some(order) = next {
        sort_by.push(MinecraftDataSort {
            key: key.to_owned(),
            order,
        });
    }
}

/** 按行数计算加载占位区域的高度。 */
fn loading_height(height: MinecraftDataLoadingHeight) -> Option<f32> {
    match height {
        MinecraftDataLoadingHeight::Pixels(pixels) => pixels.is_finite().then(|| pixels.max(1.0)),
        MinecraftDataLoadingHeight::Rows(rows) => Some(rows.max(1) as f32 * ROW_HEIGHT),
    }
}

/** 表格底部的页码和条数说明。 */
struct FooterLabel(/** 随分页条件更新的底栏文案。 */ Binding<String>);

impl Component for FooterLabel {
    /** 把数据表页脚说明放入操作行。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Rect::new(CONTROL_HEIGHT)
            .with_label(Label::new(self.0.clone(), 15.0, TEXT), Insets::default())
            .into()
    }
}

/** 表格等待数据或没有记录时的展示状态。 */
struct TableStatus {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 当前是否处于加载状态。 */
    loading: bool,
}

impl Component for TableStatus {
    /** 在挂载状态中保留表格加载动画的进度。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let phase = context.state(|| Rc::new(Cell::new(0))).clone();
        let element = Element::new(StatusPaint {
            phase: phase.clone(),
            text: self.text.clone(),
            height: self.height,
            loading: self.loading,
        });
        if self.loading {
            element.with_animation(move |now| {
                phase.set(spinner_phase(now));
                true
            })
        } else {
            element
        }
    }
}

/** 绘制表格状态提示。 */
struct StatusPaint {
    /** 用于确定当前帧外观的动画相位。 */
    phase: Rc<Cell<u64>>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 当前是否处于加载状态。 */
    loading: bool,
}

impl ElementExt for StatusPaint {
    /** 按当前表格状态预留提示区域高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制加载指示器或空表提示。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        if bounds.height < 64.0 {
            Label::paint_text(out, &self.text.get(), bounds, 15.0, TEXT, true);
            return;
        }
        let center = bounds.x + bounds.width * 0.5;
        let y = bounds.y + (bounds.height - 62.0) * 0.5;
        if self.loading {
            paint_spinner(out, center - 14.0, y, 28.0, self.phase.get(), TEXT);
        } else if bounds.width >= 42.0 {
            paint_framed(
                out,
                Bounds {
                    x: center - 21.0,
                    y,
                    width: 42.0,
                    height: 32.0,
                },
                Bevel::highlighted(SURFACE, 10, 0),
                TEXT_MUTED,
                (2.0, INK),
            );
            rect(out, center - 12.0, y + 10.0, 24.0, 2.0, TEXT_MUTED);
            rect(out, center - 12.0, y + 18.0, 24.0, 2.0, TEXT_MUTED);
        }
        Label::paint_text(
            out,
            &self.text.get(),
            Bounds {
                y: y + 42.0,
                height: 20.0,
                ..bounds
            },
            15.0,
            TEXT,
            true,
        );
    }
}
