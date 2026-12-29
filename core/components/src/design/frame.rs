/*! 组件外框与嵌套环境。 */

/** 由分区、列表和复合视图提供。嵌套的控件默认省去重复的外框。 */
pub struct NestedContent;

/** 外框可以由环境决定，也可以在局部强制开启或关闭。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameMode {
    /** 根据当前配置自动选择。 */
    #[default]
    Auto,
    /** 始终绘制外框。 */
    Framed,
    /** 省略外框。 */
    Frameless,
}

impl FrameMode {
    /** 自动模式下使用调用方给出的边框默认值，显式模式优先。 */
    pub const fn resolve(self, default: bool) -> bool {
        match self {
            Self::Auto => default,
            Self::Framed => true,
            Self::Frameless => false,
        }
    }
}

impl From<bool> for FrameMode {
    /** 将输入转换为 FrameMode，保留原值的类型语义。 */
    fn from(frame: bool) -> Self {
        if frame { Self::Framed } else { Self::Frameless }
    }
}

/** 外层面板已绘制正文底色，内部的自动分区沿用该表面。普通输入框仍可保留自己的边框。 */
pub(crate) struct PanelBody;
