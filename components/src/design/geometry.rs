/*! Ore UI 控件共用的逻辑像素尺寸。 */

/** 结构分界线、分组线和选中边缘共用的逻辑线宽。 */
pub(crate) const BORDER_WIDTH: f32 = minecraftui_core::BorderFrame::WIDTH;
pub(crate) const LIST_ROW_HEIGHT: f32 = 52.0;
pub(crate) const LIST_SUBTITLE_HEIGHT: f32 = 68.0;
pub(crate) const GROUP_HEIGHT: f32 = 40.0;
pub(crate) const LIST_INSET: f32 = 16.0;
pub(crate) const LIST_ICON_GAP: f32 = 12.0;
pub(crate) const DEFAULT_ICON_SIZE: f32 = 24.0;

/** 过滤无效尺寸，让条目仍可继承父控件的图标大小。 */
pub(crate) fn valid_icon_size(size: f32) -> Option<f32> {
    (size.is_finite() && size > 0.0).then_some(size)
}
