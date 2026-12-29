/*! 表格与数据表格的声明式入口。 */
use super::*;

impl Ui {
    /** 声明表格。用独立的表头、表体和表尾呈现静态结构化数据。 */
    #[track_caller]
    pub fn table(&mut self) -> Builder<'_, MinecraftTable> {
        let id = self.identity("table");
        self.component_with_identity(id, MinecraftTable::new())
    }

    /** 声明数据表格。在表格上提供排序、筛选、分页和行选择。 */
    #[track_caller]
    pub fn data_table(&mut self) -> Builder<'_, MinecraftDataTable> {
        let id = self.identity("data_table");
        self.component_with_identity(id, MinecraftDataTable::new())
    }
}

control_properties!(MinecraftTable {
    /** 设置表格说明文字。 */
    caption: impl Into<Binding<String>>,
    /** 控制鼠标悬停时是否突出显示所在行。 */
    hover: bool,
    /** 交替使用两种行背景色。 */
    striped: bool,
    /** 禁用行高亮和表格提供的单元格激活。 */
    disabled: impl Into<Binding<bool>>,
    /** 指定列宽。 */
    column_widths: Vec<Option<f32>>,
    /** 设置表格行高。 */
    row_height: f32,
    /** 设置表头，每行使用稳定的 ID。 */
    header_rows: Vec<MinecraftTableRow>,
    /** 提供表格正文行。 */
    rows: Vec<MinecraftTableRow>,
    /** 提供表尾汇总行。 */
    footer_rows: Vec<MinecraftTableRow>,
});

control_properties!(MinecraftDataTable {
    /** 声明列、表头和单元格的呈现方式。 */
    columns: Vec<MinecraftDataColumn>,
    /** 接收固定数据或响应式快照。 */
    rows: impl Into<Binding<Rc<[MinecraftDataRow]>>>,
    /** 选择数据表格的处理模式。 */
    mode: MinecraftDataTableMode,
    /** 设置服务端的总数据量。 */
    items_length: impl Into<Binding<usize>>,
    /** 双向绑定分页、排序等表格选项。 */
    bind_options: impl Into<Signal<MinecraftDataTableOptions>>,
    /** 指定用户可选择的每页条数。 */
    items_per_page_options: Vec<usize>,
    /** 双向绑定选中值，写入时保留原信号身份。 */
    bind_selection: impl Into<Signal<Vec<String>>>,
    /** 在表格中显示行选择控件。 */
    show_select: bool,
    /** 允许同时按多列排序。 */
    multi_sort: bool,
    /** 设置加载状态。 */
    loading: impl Into<Binding<bool>>,
    /** 加载时按内容自动确定占位高度。 */
    loading_auto_height: bool,
    /** 指定加载内容的占位高度。 */
    loading_height: MinecraftDataLoadingHeight,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 表格没有数据时显示的文案。 */
    no_data_text: impl Into<Binding<String>>,
    /** 设置加载时显示的文案。 */
    loading_text: impl Into<Binding<String>>,
    /** 设置每页条数选择器的标签。 */
    items_per_page_text: impl Into<Binding<String>>,
    /** 用户修改选项后调用。 */
    on_options_change: impl FnMut(ValueChange<MinecraftDataTableOptions>) + 'static,
    /** 行选择变更时返回业务键和输入来源。 */
    on_selection_change: impl FnMut(ValueChange<Vec<String>>) + 'static,
});

content_methods!(MinecraftDataTable {
    /** 自定义空表格的内部布局。 */
    no_data_content,
    /** 自定义加载过程中的占位内容。 */
    loading_content,
});
