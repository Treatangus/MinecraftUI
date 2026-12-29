/*! Minecraft Ore UI 控件。分类模块和根导出指向同一套实现。 */
#![deny(missing_docs)]

/** 常用控件。 */
pub mod basic;
pub use basic::*;
/** 表格与数据。 */
pub mod data;
pub use data::*;
/** 进度与反馈。 */
pub mod feedback;
pub use feedback::*;
/** 表单与编辑。 */
pub mod forms;
pub use forms::*;
/** 弹层和对话框。 */
pub mod layers;
pub use layers::*;
/** 栅格与滚动。 */
pub mod layout;
pub use layout::*;
/** 图像、图标与媒体。 */
pub mod media;
pub use media::*;
/** 导航与选择。 */
pub mod navigation;
pub use navigation::*;
/** 应用资源与图片缓存。 */
pub mod resources;
/** 应用窗口与导航栏。 */
pub mod shell;
pub use shell::*;
/** 卡片、分区与展开面板。 */
pub mod surfaces;
pub use surfaces::*;
/** 文本与本地化。 */
pub mod text;
pub use text::*;
/** 定义可复用的主题、密度、外框与颜色。 */
pub mod design;
pub use design::theme::{MinecraftTheme, MinecraftThemeColors, OreUiTheme};
pub use design::{Color, Density, FrameMode, Motion, ThemeColor, Typography};
use design::{
    colors as oreui_colors, geometry as oreui_size, paint as ore_ui, theme as oreui_theme,
};
/** 可选的本地检查器。面板是独立的 Ore UI 场景，检查业务树时不会选到面板本身。 */
#[cfg(feature = "inspector")]
mod inspector;
#[cfg(feature = "inspector")]
pub use inspector::Inspector;
/** Ore 控件的声明式构造和公共属性。 */
mod dsl;
pub use dsl::{Builder, Layer, LayerDismissReason, Modifier, Size, StackContent, Ui};

/** 需要延迟构建的子节点。仅在框架内部使用，应用的组合函数直接接收 Ui。 */
type NodeContent = std::rc::Rc<dyn Fn() -> Vec<minecraftui_runtime::Node>>;
/** 保留调用方捕获的可变状态，闭包可由同一控件的不同输入路径共用。 */
type EventHandler<Event, Result = ()> = std::rc::Rc<std::cell::RefCell<dyn FnMut(Event) -> Result>>;
/** 变更事件携带旧值、新值与输入来源。 */
type ChangeHandler<Value> = EventHandler<minecraftui_runtime::ValueChange<Value>>;
/** 多个交互路径共用的激活回调，参数标记真实的输入来源。 */
type ActivationHandler = EventHandler<minecraftui_runtime::InputSource>;
/** 无参数的关闭、取消或清空通知。 */
type NotificationHandler = std::rc::Rc<std::cell::RefCell<dyn FnMut()>>;

/** 同一位置的重复声明按出现次序区分，其他位置条件前插时保留原有局部身份。
仅用于应用栏、栅格列等短序列。可重排的业务集合由数据键标识。
*/
#[track_caller]
fn append_child<T>(siblings: &mut Vec<(String, T)>, child: T) {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    std::panic::Location::caller().hash(&mut hash);
    let prefix = format!("@{:x}.", hash.finish());
    let order = siblings
        .iter()
        .filter(|(id, _)| id.starts_with(&prefix))
        .count();
    siblings.push((format!("{prefix}{order}"), child));
}

/** 用同类型的新声明更新无局部状态的控件及其回调。 */
fn replace_props<T: minecraftui_runtime::Control>(
    current: &mut T,
    declaration: &mut dyn minecraftui_runtime::Control,
) -> bool {
    let Some(next) = declaration.as_any_mut().downcast_mut::<T>() else {
        return false;
    };
    std::mem::swap(current, next);
    true
}

/** 只在测试时读取已核定的行为。构造器和文档的断言相互独立。 */
#[cfg(test)]
fn verify_default(key: &str, actual: bool) {
    let metadata: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/src/defaults.json")).unwrap();
    assert!(actual, "{key} 的约定默认值为 true");
    assert_eq!(metadata[key]["value"].as_bool(), Some(actual), "{key}");
    assert!(
        metadata[key]["when"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "{key}"
    );
}
