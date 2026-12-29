/*! 表单与编辑。 */
/** 开关、单选与复选共用的标签定位，以及单选和复选的外观配置。 */
pub(crate) mod choice;
/** 整数离散范围与共享字段。输入框草稿归编辑器，已提交值由字段保存。 */
mod field;
pub use field::{IntField, IntScale};
/** 使用可编辑搜索和键盘高亮选择建议项。 */
pub(crate) mod minecraft_autocomplete;
/** 复选框的勾选、混合状态和像素指示器。 */
pub(crate) mod minecraft_checkbox;
/** 选取文件的控件及宿主请求通道。普通文件选择仅传递元数据。 */
pub(crate) mod minecraft_file_input;
/** 组合字段、表单数据、同步校验与提交操作。 */
pub(crate) mod minecraft_form;
/** 为输入控件组合标签、说明与校验消息。 */
pub(crate) mod minecraft_form_field;
/** 以独立的数值编辑、校验与步进逻辑组合输入框。 */
pub(crate) mod minecraft_number_input;
/** 单选项的响应式值、事件和矩阵绘制。 */
pub(crate) mod minecraft_radio;
/** 把多个单选项组合在同一条选择状态下。 */
pub(crate) mod minecraft_radio_group;
/** 带浮动选项列表的单选下拉框。 */
pub(crate) mod minecraft_select;
/** 复用原生编辑器的多行输入控件。 */
pub(crate) mod minecraft_text_area;
/** Ore UI 单行输入框及多行输入框共用的编辑逻辑。 */
pub(crate) mod minecraft_text_field;

pub use minecraft_autocomplete::MinecraftAutocomplete;
pub use minecraft_checkbox::MinecraftCheckbox;
pub use minecraft_file_input::{
    MinecraftFileInput, MinecraftFileInputVariant, MinecraftFileLocation, MinecraftFilePicker,
    MinecraftFilePickerRequest, MinecraftFilePickerResult, MinecraftSelectedFile,
};
pub use minecraft_form::{
    MinecraftForm, MinecraftFormActions, MinecraftFormHandle, MinecraftFormResult,
    MinecraftValidateOn,
};
pub use minecraft_form_field::MinecraftFormField;
pub use minecraft_number_input::MinecraftNumberInput;
pub use minecraft_number_input::{MinecraftNumberBinding, MinecraftNumberInputLayout};
pub use minecraft_radio::MinecraftRadio;
pub use minecraft_radio_group::{
    MinecraftRadioGroup, MinecraftRadioGroupDirection, MinecraftRadioOption,
};
pub use minecraft_select::{MinecraftSelect, MinecraftSelectOption, MinecraftSelectPresentation};
pub use minecraft_text_area::MinecraftTextArea;
pub use minecraft_text_field::{
    MinecraftTextField, MinecraftTextFieldVariant, MinecraftTextFilter,
};
