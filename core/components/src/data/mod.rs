/*! 表格与数据。 */
/** 用表格、复选框和分页组件组织可检索的数据列表。 */
pub(crate) mod minecraft_data_table;
/** 表格负责共享列宽、表头和行配色，单元格可以使用任意声明式内容。 */
pub(crate) mod minecraft_table;

pub use minecraft_data_table::{
    MinecraftDataColumn, MinecraftDataLoadingHeight, MinecraftDataRow, MinecraftDataSort,
    MinecraftDataSortOrder, MinecraftDataTable, MinecraftDataTableMode, MinecraftDataTableOptions,
    MinecraftDataValue,
};
pub use minecraft_table::{
    MinecraftTable, MinecraftTableAlign, MinecraftTableCell, MinecraftTableRow,
};
