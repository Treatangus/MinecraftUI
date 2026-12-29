/*! Gallery 内可以跨页面和对话框使用的组合视图。 */
/** 用展开面板和可见性组合粒子设置。 */
pub mod advanced;
/** 音量表单只编辑调用者传入的状态，页面和弹窗共用。 */
pub mod audio;
/** 用进度条和按钮展示下载任务的可用操作。 */
pub mod downloads;
/** 组合模组的主开关和独立操作菜单。 */
pub mod mods;
/** 一个普通 Rust 函数封装可复用的 Ore UI 设置行。 */
pub mod notification;
/** 组合头像、文本框和提交按钮，隔离编辑中的草稿。 */
pub mod profile;
/** 同一行内的文字和选择框按可用宽度换行，控件的逻辑父级保持不变。 */
pub mod rendering;
/** 用查询词和安装状态共同筛选资源包。 */
pub mod search;
/** 同一个业务数值有拖动和直接输入两种编辑方式。 */
pub mod sensitivity;
/** 组合可折叠版本列表，并按稳定分组保留选择。 */
pub mod versions;
