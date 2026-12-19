//! Ore UI 控件共用的逻辑像素尺寸。

/// 结构分界线、分组线和选中边缘共用的逻辑线宽。
pub(crate) const BORDER_WIDTH: f32 = minecraftui_core::BorderFrame::WIDTH;
pub(crate) const LIST_ROW_HEIGHT: f32 = 52.0;
pub(crate) const LIST_SUBTITLE_HEIGHT: f32 = 68.0;
pub(crate) const GROUP_HEIGHT: f32 = 40.0;
pub(crate) const LIST_INSET: f32 = 16.0;
pub(crate) const LIST_ICON_GAP: f32 = 12.0;
pub(crate) const DEFAULT_ICON_SIZE: f32 = 24.0;

/// 过滤无效尺寸，让条目仍可继承父控件的图标大小。
pub(crate) fn valid_icon_size(size: f32) -> Option<f32> {
    (size.is_finite() && size > 0.0).then_some(size)
}

/// 用同一档预设取控件尺寸、字号和图标尺寸。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OreUiSize {
    ExtraSmall,
    Small,
    #[default]
    Medium,
    Large,
}

impl OreUiSize {
    /// 标准按钮宽度，也可用作其他控件的首选宽度。
    pub const fn control_width(self) -> f32 {
        match self {
            Self::ExtraSmall => 100.0,
            Self::Small => 130.0,
            Self::Medium => 200.0,
            Self::Large => 272.0,
        }
    }

    /// 标准单行控件高度。
    pub const fn control_height(self) -> f32 {
        match self {
            Self::ExtraSmall => 28.0,
            Self::Small => 34.0,
            Self::Medium => 40.0,
            Self::Large => 48.0,
        }
    }

    /// 单行控件标签字号。
    pub const fn font_size(self) -> f32 {
        match self {
            Self::ExtraSmall => 12.0,
            Self::Small | Self::Medium => 15.0,
            Self::Large => 18.0,
        }
    }

    /// 单行控件内图标的建议边长。
    pub const fn icon_size(self) -> f32 {
        match self {
            Self::ExtraSmall => 16.0,
            Self::Small => 20.0,
            Self::Medium => 24.0,
            Self::Large => 28.0,
        }
    }
}

impl From<OreUiSize> for (f32, f32) {
    fn from(size: OreUiSize) -> Self {
        (size.control_width(), size.control_height())
    }
}
